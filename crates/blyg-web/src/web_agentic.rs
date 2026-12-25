//! --- web-agentic --- Reading's Agentic feed tab in a browser, as studio
//! 0.75 (contract 7.3.0) and Burrow desktop 0.31.0 have it
//! (`crates/blyg-app/src/reading/agentic.rs`; the rules are
//! `blyg_core::agentic`'s):
//!
//! - **The edition** (`GET /api/agentic/default`, asked only where the
//!   capabilities list `getAgentic`): a masthead, then sections of cards.
//!   A card's headline, summary and reason are the assistant's words; a
//!   held post's own title and opening words are its author's.
//! - **Who writes it** (`agenticDriver`): the built-in digest, an external
//!   agent with a token, or nobody (off). How often the digest writes
//!   (`agenticFrequency`) and hiding the tab while it's off
//!   (`agenticHidden`) are settings rows shown only where the blyg has the
//!   key (Blyg › Agentic feed), saved with a partial `PATCH /api/settings`.
//! - **Regenerate now** (`POST /api/agentic/default/regenerate`, gated on
//!   `regenerateAgentic`), offered while the digest writes the feed: slow
//!   (the studio runs its discovery first), one at a time.
//! - **Outside entries**: a verified mention of your post, drawn from its
//!   receipt (it opens the page that mentioned you), and the latest on a
//!   blyg the digest met (read live in Peek, with Subscribe).
//!
//! Everything in an edition is remote input: the page draws it as text
//! (`www/web-reading.js`'s `--- web-agentic ---` part escapes every field), and links are http(s) only
//! (`blyg_core::agentic` drops any other). The web app has no writer of
//! its own, so there's nothing here to defer to the driver.

use blyg_core::ReadingItem;
use blyg_core::access_ai::ServerAiSettings;
use blyg_core::agentic::{
    self as core, DEFAULT_FEED, Driver, Edition, Frequency, Layout, Placed, Present, Regenerate,
    Target, grouped,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::api::{self, ApiError};
use crate::read_api::key_of;
use crate::{Burrow, at, json};

/// How long an edition read stays fresh before the tab asks again.
const FRESH_MS: f64 = 60_000.0;

/// The page's keys for the tab's actions (`www/keys.js`).
pub const REGENERATE_KEY: &str = "⌃⇧E";
pub const SUBSCRIBE_KEY: &str = "⌃⇧U";

/// The masthead's mark on the assistant's words.
pub const ASSISTANT_BADGE: &str = "✦ written by your assistant";
pub const REGENERATE: &str = "Regenerate now";
pub const REGENERATING: &str = "Regenerating…";

/// The empty tab while the built-in digest writes the feed (the studio's
/// words).
pub const EMPTY_RESIDENT: &str = "No edition yet. The built-in digest finds nothing to put in \
     it yet: no long new posts, conversations, mentions or newly active blygs.";

/// The empty tab while an outside agent writes it (the studio's words, with
/// the web app's place for the setting).
pub const EMPTY_EXTERNAL: &str = "No edition yet. An external agent with a token writes it \
     (PUT /api/agentic/default), or choose the built-in digest in Blyg › Agentic feed.";

/// The tab while the feed is off.
pub const OFF: &str =
    "The Agentic feed is off. Turn it on, or hide this tab, in Blyg › Agentic feed.";

/// With an external agent: how to give it a token (the studio's words).
pub const EXTERNAL_HINT: &str = "Give your agent a token with owner:read, owner:manage and \
     owner:private (Blyg › Client access), and paste it into the agent. It reads your reading \
     and writes the edition with PUT /api/agentic/default. Burrow desktop's own AI is one \
     such agent.";

/// Under the digest's frequency.
pub const FREQUENCY_HINT: &str =
    "In your timezone. Regenerate now (⌃⇧E) on the tab writes one at any time.";

/// "Regenerate now", as it stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Regen {
    #[default]
    Idle,
    Busy,
    Failed(String),
}

/// The tab's state. Nothing in it is persisted: a reload reads it again.
#[derive(Debug, Default)]
pub struct WebAgentic {
    /// The blyg's AI settings as last read (live; `None` until read).
    settings: Option<ServerAiSettings>,
    /// The demo's settings (its pretend blyg's), once changed.
    demo_settings: Option<ServerAiSettings>,
    /// The capabilities list `getAgentic` / `regenerateAgentic` (`None`:
    /// not read yet).
    serves: Option<bool>,
    regenerates: Option<bool>,
    edition: Option<Edition>,
    /// When the edition was last asked for, and whether that's in flight.
    asked_at: Option<f64>,
    in_flight: bool,
    /// The last read failed, in words.
    error: Option<String>,
    regen: Regen,
}

/// The demo's pretend blyg: the built-in digest writes it, daily.
fn demo_settings() -> ServerAiSettings {
    ServerAiSettings {
        agentic_title: Some(String::new()),
        agentic_driver: Some(Driver::Resident),
        agentic_frequency: Some(Frequency::Daily),
        agentic_hidden: Some(false),
        ..ServerAiSettings::default()
    }
}

fn err(text: impl Into<String>) -> String {
    json(&json!({ "error": text.into() }))
}

/// What the empty tab says, by who writes it (an older studio, or one not
/// read yet: what the feed is and how one gets made).
pub fn empty_words(driver: Option<Driver>) -> &'static str {
    match driver {
        Some(Driver::Resident) => EMPTY_RESIDENT,
        Some(Driver::External) => EMPTY_EXTERNAL,
        Some(Driver::Off) => OFF,
        None => crate::web_reading::AGENTIC_EMPTY,
    }
}

/// What the tab says when "Regenerate now" didn't write an edition.
fn regenerate_failed_words(r: &Regenerate) -> String {
    match r {
        Regenerate::NotResident => {
            "The built-in digest doesn't write this feed: choose it in Blyg › Agentic feed.".into()
        }
        Regenerate::NotOffered => "Your blyg's studio doesn't offer Regenerate now.".into(),
        Regenerate::Written(_) => String::new(),
    }
}

/// The web's answer as the one `blyg_core::agentic::regenerate_answer`
/// reads (a 409 is "not resident", a 404 "not offered").
fn as_core(r: Result<Value, ApiError>) -> blyg_core::backend::Result<Value> {
    use blyg_core::CoreError;
    r.map_err(|e| match e {
        ApiError::NotFound => CoreError::NotFound,
        ApiError::Rejected {
            status,
            message,
            details,
        } => CoreError::Rejected {
            status,
            message,
            details,
        },
        other => CoreError::Other(other.message()),
    })
}

/// A day as a card shows it: "20 Nov 2026" (UTC; the browser's own zone
/// isn't known to the Rust).
fn day_words(iso: &str) -> Option<String> {
    let t = DateTime::parse_from_rfc3339(iso).ok()?;
    Some(t.with_timezone(&Utc).format("%-d %b %Y").to_string())
}

/// The masthead's line: who wrote it, with what, when, and the mark.
fn masthead_meta(l: &Layout, when: Option<String>) -> String {
    let mut s = format!("by {}", l.agent.name);
    if let Some(m) = &l.agent.model {
        if l.agent.name.contains('(') {
            s.push_str(&format!(" · {m}"));
        } else {
            s.push_str(&format!(" ({m})"));
        }
    }
    if let Some(w) = when {
        s.push_str(&format!(" · {w}"));
    }
    s.push_str(&format!(" · {ASSISTANT_BADGE}"));
    s
}

/// A held post's own title and its text after the title, on one line.
fn title_and_words(md: &str) -> (Option<String>, String) {
    let all = blyg_core::plain_text(md);
    let title = blyg_core::plain_title(md);
    let after = match &title {
        Some(t) => all
            .strip_prefix(t.as_str())
            .unwrap_or(&all)
            .trim()
            .to_string(),
        None => all.clone(),
    };
    (title.filter(|t| !t.is_empty()), after)
}

fn clip(s: &str, n: usize) -> String {
    blyg_core::text::clip(s, n).into_owned()
}

/// One card, as the page draws it (every text is drawn as text).
fn card(
    si: usize,
    ei: usize,
    p: &Placed,
    rows: &[ReadingItem],
    now: DateTime<Utc>,
) -> serde_json::Map<String, Value> {
    let mut c = serde_json::Map::new();
    c.insert("si".into(), json!(si));
    c.insert("ei".into(), json!(ei));
    c.insert("summary".into(), json!(p.summary));
    c.insert("reason".into(), json!(p.reason));
    let assistant = |own: String| match &p.headline {
        Some(h) => (h.clone(), true),
        None => (own, false),
    };
    match &p.target {
        Target::Mention(m) => {
            let r = &m.receipt;
            let (headline, generated) = assistant(r.said());
            let mut parts = Vec::new();
            let host = r.host();
            if !host.is_empty() {
                parts.push(host);
            }
            if let Some(d) = r.verified_at.as_deref().and_then(day_words) {
                parts.push(d);
            }
            let yours = r.target_item_id.as_ref().map(|sid| {
                let key = rows
                    .iter()
                    .find(|row| blyg_core::own::is_own_row(row) && row.remote_id.as_str() == sid)
                    .map(key_of);
                json!({ "server": sid, "key": key })
            });
            c.insert("kind".into(), json!("mention"));
            c.insert("headline".into(), json!(headline));
            c.insert("generated".into(), json!(generated));
            c.insert("byline".into(), json!(parts.join(" · ")));
            c.insert("page".into(), json!(r.source_page));
            c.insert("yourPost".into(), yours.unwrap_or(Value::Null));
        }
        Target::Remote(r) => {
            let (headline, generated) = assistant(r.said());
            c.insert("kind".into(), json!("remote"));
            c.insert("headline".into(), json!(headline));
            c.insert("generated".into(), json!(generated));
            c.insert(
                "byline".into(),
                json!(format!("{} · {}", r.name(), r.where_met())),
            );
            c.insert("origin".into(), json!(r.origin));
            c.insert("id".into(), json!(r.id));
            c.insert("subscribe".into(), json!(r.origin));
        }
        Target::Reading { sub, remote_id } => {
            let held = rows
                .iter()
                .find(|r| r.subscription_id == *sub && r.remote_id == *remote_id);
            let (own_title, after) = match held.map(|r| title_and_words(&r.content_md)) {
                Some((t, a)) => (t, Some(a)),
                None => (None, None),
            };
            let (headline, generated) = match (&p.headline, own_title) {
                (Some(h), _) => (h.clone(), true),
                (None, Some(t)) => (t, false),
                (None, None) => match after.as_deref().filter(|a| !a.is_empty()) {
                    Some(a) => (clip(a, 90), false),
                    None => ("untitled".to_string(), false),
                },
            };
            c.insert("headline".into(), json!(headline));
            c.insert("generated".into(), json!(generated));
            match held {
                None => {
                    c.insert("kind".into(), json!("missing"));
                    c.insert(
                        "byline".into(),
                        json!("Not here yet · it arrives with the next refresh"),
                    );
                }
                Some(r) => {
                    let who = if blyg_core::own::is_own_row(r) {
                        crate::reading::own::OWN_LABEL.to_string()
                    } else {
                        r.subscription_title.clone()
                    };
                    let mut byline = format!("{who} · {}", crate::reading::vm::when_label(r, now));
                    if p.changed_since() || p.version.is_some_and(|v| r.version > v) {
                        byline.push_str(" · changed since the assistant read it");
                    }
                    let excerpt = match p.present {
                        Present::Full => after.filter(|a| !a.is_empty()),
                        Present::Excerpt if p.summary.is_none() => {
                            after.filter(|a| !a.is_empty()).map(|a| clip(&a, 280))
                        }
                        _ => None,
                    };
                    c.insert("kind".into(), json!("held"));
                    c.insert("key".into(), json!(key_of(r)));
                    c.insert("byline".into(), json!(byline));
                    c.insert("excerpt".into(), json!(excerpt));
                }
            }
        }
    }
    c
}

/// --- web reading --- The studio's words for the Agentic feed's prompt.
pub const PROMPT_LABEL: &str =
    "Agentic feed prompt: how your assistant should organize what you read";
pub const PROMPT_PLACEHOLDER: &str = "e.g. Prioritize tech news and significant updates to items \
     I have interacted with or liked. Deprioritize sports content, trivial updates, and items like \
     ones I have disliked.";
pub const PROMPT_HINT: &str = "The Agentic feed is an assistant who organizes your reading for \
     you: it makes editorial judgments about what you should see and how, which the Feed never \
     does. This prompt is its brief. It will read your signals (more / less like this, hoppers, \
     stubs, forks and quotes) to know what you want more of and have engaged with.";

impl Burrow {
    /// The AI settings that hold now: the blyg's, or the demo's.
    fn ag_settings(&self) -> Option<ServerAiSettings> {
        if self.is_live() {
            self.ag.settings.clone()
        } else {
            Some(self.ag.demo_settings.clone().unwrap_or_else(demo_settings))
        }
    }

    fn ag_driver(&self) -> Option<Driver> {
        self.ag_settings().and_then(|s| s.agentic_driver)
    }

    /// `GET /api/capabilities` was read (`wr_loaded`).
    pub(crate) fn ag_capabilities(&mut self, caps: &Value) {
        self.ag.serves = Some(core::serves(caps));
        self.ag.regenerates = Some(core::serves_regenerate(caps));
    }

    /// Regenerate now is offered: the digest writes the feed, and the blyg
    /// lets this session ask (the demo always).
    fn ag_regenerate_offered(&self) -> bool {
        self.ag_driver() == Some(Driver::Resident)
            && (!self.is_live() || self.ag.regenerates == Some(true))
    }

    /// The edition to draw (the demo's sample, unless it was cleared).
    fn ag_edition(&self) -> Option<Edition> {
        if self.is_live() {
            return self.ag.edition.clone();
        }
        let title = core::title_or_default(
            self.ag_settings()
                .and_then(|s| s.agentic_title)
                .as_deref()
                .unwrap_or(""),
        );
        Some(crate::seed::studio069_seed::edition(&self.rd.rows, &title))
    }
}

#[wasm_bindgen]
impl Burrow {
    /// `GET /api/settings` as read: who writes the feed, and the rest of
    /// the blyg's AI settings.
    pub fn ag_set_settings(&mut self, body: &str) {
        if let Ok(v) = serde_json::from_str::<Value>(body)
            && v.is_object()
        {
            self.ag.settings = Some(ServerAiSettings::from_json(&v));
        }
    }

    /// Reading lists the tab: hidden only while the feed is off and the
    /// owner chose to hide it.
    pub fn ag_tab_shown(&self) -> bool {
        let s = self.ag_settings();
        core::tab_shown(
            s.as_ref().and_then(|s| s.agentic_driver),
            s.as_ref().and_then(|s| s.agentic_hidden),
        )
    }

    /// The edition's read, when it's due: `{req}`, else `null` (the demo,
    /// a blyg that doesn't offer editions, offline, one in flight, or read
    /// in the last minute).
    pub fn ag_read_request(&mut self, now_ms: f64) -> String {
        let fresh = self.ag.asked_at.is_some_and(|t| now_ms - t < FRESH_MS);
        if !self.is_live()
            || self.offline
            || self.ag.serves != Some(true)
            || self.ag.in_flight
            || fresh
        {
            return "null".into();
        }
        self.ag.in_flight = true;
        self.ag.asked_at = Some(now_ms);
        json(&json!({ "req": api::Request::get(format!("/api/agentic/{DEFAULT_FEED}")) }))
    }

    /// The blyg's answer to the edition's read. A failed read keeps what
    /// was shown and says so.
    pub fn ag_read_answer(&mut self, status: u16, body: &str) -> String {
        self.ag.in_flight = false;
        match api::read(status, body, None) {
            Ok(v) => match core::parse_edition(&v) {
                Some(e) => {
                    self.ag.edition = Some(e);
                    self.ag.error = None;
                    json(&json!({ "ok": true }))
                }
                None => {
                    self.ag.error = Some("The blyg answered without an edition".into());
                    err("The blyg answered without an edition")
                }
            },
            // No such feed yet, or not offered: nothing to draw.
            Err(ApiError::NotFound) => {
                self.ag.edition = None;
                self.ag.error = None;
                json(&json!({ "ok": true }))
            }
            Err(e) => {
                self.ag.error = Some(format!("Couldn't read the edition: {}", e.message()));
                err(e.message())
            }
        }
    }

    /// What the tab draws: `{title, driver, regenerate, empty, settings,
    /// masthead, sections, error}`. `sections[].cards[]` are `{si, ei,
    /// kind: held|missing|mention|remote, headline, generated, byline,
    /// summary, reason, excerpt?, key?, page?, yourPost?, origin?, id?,
    /// subscribe?, also: [card]}`.
    pub fn ag_view(&self, now_ms: f64) -> String {
        let now = at(now_ms);
        let s = self.ag_settings();
        let driver = s.as_ref().and_then(|s| s.agentic_driver);
        let title = core::title_or_default(
            s.as_ref()
                .and_then(|s| s.agentic_title.as_deref())
                .unwrap_or(""),
        );
        let regenerate = self.ag_regenerate_offered().then(|| {
            let busy = self.ag.regen == Regen::Busy;
            json!({
                "label": if busy { REGENERATING } else { REGENERATE },
                "busy": busy,
                "key": REGENERATE_KEY,
                "failed": match &self.ag.regen { Regen::Failed(w) => Some(w.clone()), _ => None },
            })
        });
        let edition = self
            .ag_edition()
            .filter(|e| !e.is_empty() && driver != Some(Driver::Off));
        let mut sections = Vec::new();
        let mut masthead = Value::Null;
        if let Some(l) = edition.as_ref().and_then(|e| e.layout.as_ref()) {
            let when = l
                .generated_at
                .as_deref()
                .or(edition.as_ref().and_then(|e| e.updated_at.as_deref()))
                .and_then(day_words);
            masthead = json!({
                "title": l.title.clone().unwrap_or_else(|| title.clone()),
                "meta": masthead_meta(l, when),
                "lede": l.lede,
            });
            for (si, sec) in l.sections.iter().enumerate() {
                let cards: Vec<Value> = grouped(&sec.entries)
                    .into_iter()
                    .map(|g| {
                        let mut c = card(si, g.lead, &sec.entries[g.lead], &self.rd.rows, now);
                        let also: Vec<Value> = g
                            .also
                            .iter()
                            .map(|&ei| {
                                Value::Object(card(si, ei, &sec.entries[ei], &self.rd.rows, now))
                            })
                            .collect();
                        c.insert("also".into(), json!(also));
                        Value::Object(c)
                    })
                    .collect();
                sections.push(json!({
                    "title": sec.title,
                    "kind": sec.kind.wire(),
                    "note": sec.note,
                    "cards": cards,
                }));
            }
        }
        let empty = edition.is_none().then(|| empty_words(driver));
        json(&json!({
            "title": title,
            "driver": driver.map(Driver::wire),
            "regenerate": regenerate,
            "empty": empty,
            "settings": matches!(driver, Some(Driver::External | Driver::Off)) && edition.is_none(),
            "masthead": masthead,
            "sections": sections,
            "error": self.ag.error,
            "subscribeKey": SUBSCRIBE_KEY,
            "live": self.is_live(),
        }))
    }

    /// Regenerate now: `{req}` (live), `{done}` (the demo, in place), or
    /// `{nothing}` (not offered, or one is out).
    pub fn ag_regenerate(&mut self) -> String {
        if !self.ag_regenerate_offered() {
            return json(&json!({ "nothing": "The built-in digest doesn't write this feed" }));
        }
        if self.ag.regen == Regen::Busy {
            return json(&json!({ "nothing": REGENERATING }));
        }
        if !self.is_live() {
            self.ag.regen = Regen::Idle;
            return json(&json!({
                "done": "A fresh edition (the demo's sample: nothing is sent anywhere)"
            }));
        }
        if self.offline {
            return json(&json!({ "nothing": "Regenerate now needs a connection" }));
        }
        self.ag.regen = Regen::Busy;
        json(&json!({ "req": {
            "method": "POST",
            "path": format!("/api/agentic/{DEFAULT_FEED}/regenerate"),
        } }))
    }

    /// The blyg's answer to Regenerate now: `{done}`, or `{failed, settings}`
    /// (`settings`: read the settings again, the driver may have moved).
    pub fn ag_regenerated(&mut self, status: u16, body: &str) -> String {
        match core::regenerate_answer(as_core(api::read(status, body, None))) {
            Ok(Regenerate::Written(e)) => {
                self.ag.regen = Regen::Idle;
                self.ag.error = None;
                self.ag.edition = Some(*e);
                json(&json!({ "done": "A fresh edition" }))
            }
            Ok(other) => {
                let w = regenerate_failed_words(&other);
                self.ag.regen = Regen::Failed(w.clone());
                json(&json!({ "failed": w, "settings": true }))
            }
            Err(e) => {
                let w = format!("Couldn't regenerate: {e}");
                self.ag.regen = Regen::Failed(w.clone());
                json(&json!({ "failed": w, "settings": false }))
            }
        }
    }

    /// The settings screen: `{known, live, title, driver, frequency,
    /// hidden, has: {title, driver, frequency, hidden}, keys, drivers,
    /// frequencies, externalHint, frequencyHint}`. A row shows only where
    /// the blyg has its key; the frequency only for the digest, the hide
    /// switch only while off.
    pub fn ag_settings_form(&self) -> String {
        let s = self.ag_settings();
        let known = s.is_some();
        let s = s.unwrap_or_default();
        let driver = s.agentic_driver;
        json(&json!({
            "known": known,
            "live": self.is_live(),
            "title": s.agentic_title.clone().unwrap_or_default(),
            "driver": driver.map(Driver::wire),
            "frequency": s.agentic_frequency.unwrap_or_default().wire(),
            "hidden": s.agentic_hidden.unwrap_or(false),
            // --- web reading --- the prompt (`feedPrompt`), the studio's
            // field and words (`settings.tsx:1062-1076`).
            "prompt": s.feed_prompt.clone().unwrap_or_default(),
            "promptLabel": PROMPT_LABEL,
            "promptPlaceholder": PROMPT_PLACEHOLDER,
            "promptHint": PROMPT_HINT,
            "has": {
                "prompt": s.feed_prompt.is_some(),
                "title": s.agentic_title.is_some(),
                "driver": driver.is_some(),
                "frequency": driver == Some(Driver::Resident) && s.agentic_frequency.is_some(),
                "hidden": driver == Some(Driver::Off) && s.agentic_hidden.is_some(),
            },
            // The keys the blyg has, for the screen to show a row as the
            // driver chosen in it (not yet saved) asks.
            "keys": {
                "frequency": s.agentic_frequency.is_some(),
                "hidden": s.agentic_hidden.is_some(),
            },
            "drivers": Driver::ALL.iter().map(|d| json!({
                "wire": d.wire(), "label": d.label(), "hint": d.hint(),
            })).collect::<Vec<_>>(),
            "frequencies": Frequency::ALL.iter().map(|f| json!({
                "wire": f.wire(), "label": f.label(),
            })).collect::<Vec<_>>(),
            "externalHint": EXTERNAL_HINT,
            "frequencyHint": FREQUENCY_HINT,
            "titleMax": core::TITLE_MAX,
        }))
    }

    /// Save the screen's `{title?, driver?, frequency?, hidden?}`: `{req}`
    /// (live: a `PATCH /api/settings` of the keys that changed and no
    /// other), `{saved}` (the demo), `{nothing}` or `{error}`.
    pub fn ag_settings_save(&mut self, form_json: &str) -> String {
        let Ok(form) = serde_json::from_str::<Value>(form_json) else {
            return err("That form doesn't read");
        };
        let Some(loaded) = self.ag_settings() else {
            return err("The blyg's settings haven't been read yet. Try again when it's back.");
        };
        let mut now = loaded.clone();
        let text = |k: &str| form.get(k).and_then(Value::as_str);
        if let (Some(t), Some(_)) = (text("title"), &loaded.agentic_title) {
            if t.trim().chars().count() > core::TITLE_MAX {
                return err(format!(
                    "The tab's name is at most {} characters",
                    core::TITLE_MAX
                ));
            }
            now.agentic_title = Some(t.to_string());
        }
        if let (Some(d), Some(_)) = (text("driver"), loaded.agentic_driver) {
            match Driver::from_wire(d) {
                Some(d) => now.agentic_driver = Some(d),
                None => return err("Choose who writes the feed"),
            }
        }
        if let (Some(f), Some(_)) = (text("frequency"), loaded.agentic_frequency)
            && let Some(f) = Frequency::from_wire(f)
        {
            now.agentic_frequency = Some(f);
        }
        if let (Some(h), Some(_)) = (
            form.get("hidden").and_then(Value::as_bool),
            loaded.agentic_hidden,
        ) {
            now.agentic_hidden = Some(h);
        }
        // --- web reading --- the prompt, where the blyg has the key.
        if let (Some(p), Some(_)) = (text("prompt"), &loaded.feed_prompt) {
            now.feed_prompt = Some(p.to_string());
        }
        let patch = now.changes_from(&loaded).to_json();
        if patch.as_object().is_none_or(|m| m.is_empty()) {
            return json(&json!({ "nothing": "Nothing changed" }));
        }
        if !self.is_live() {
            self.ag.demo_settings = Some(now);
            return json(&json!({ "saved": "Saved (the demo keeps it in this page only)" }));
        }
        if self.offline {
            return err("Saving settings needs a connection");
        }
        json(&json!({ "req": {
            "method": "PATCH",
            "path": "/api/settings",
            "body": patch,
        } }))
    }

    /// The blyg's answer to the save: the stored settings.
    pub fn ag_settings_answer(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(v) if v.is_object() => {
                self.ag.settings = Some(ServerAiSettings::from_json(&v));
                self.ag.regen = Regen::Idle;
                json(&json!({ "saved": "Settings saved" }))
            }
            Ok(_) => err("The blyg answered without its settings"),
            Err(e) => err(e.message()),
        }
    }
}
