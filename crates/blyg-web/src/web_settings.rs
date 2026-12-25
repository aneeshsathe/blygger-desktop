//! --- web settings --- The blyg's settings on the web, as the studio's
//! Settings page has them (blygger-studio 0.83 `src/ui/settings.tsx:303-1294`,
//! other repo: blygger-studio): its sections and cards in its order
//! ([`SECTIONS`]), each card shown only where the blyg reports one of its
//! keys, and every key sent only when it changed and the blyg reports it
//! (skill `capability-gating`).
//!
//! What this adds to the sheet `writing.rs` already had (profile, site,
//! writing, masthead links, quote refresh):
//!
//! - General: Mode (`defaultVisibility`), the dictionary (its own save,
//!   `GET/PUT /api/dictionary`, where the capabilities list it), update
//!   alerts (`updateCheck`, `updateFeedUrl`) and video clips
//!   (`videoClipMb` up to the blyg's `videoClipMbCeiling`, `videoClipsMax`).
//! - Feed › Home page: the public home page's order (`feedOrder`, from the
//!   blyg's `feedOrders`), the front page (a published thread) and the
//!   address of the latest posts (`postsPath`).
//! - Appearance › Theme: the public theme (Auto, the presets, Custom where
//!   the blyg keeps one), the custom-theme editor (`web_theme.rs`: its
//!   palette, dark companion and name) and the typeface.
//! - Links › Main menu: where it sits, its threads, your links and the
//!   standard links.
//! - AI: a model per function from `GET /api/ai/models`, the TK house
//!   style, drafted change notes and the summaries' instructions.
//! - Network: Webmentions and collection feeds.
//! - Extensions: the studio's compiled extensions, on or off (from its
//!   capabilities).
//!
//! Not here, and why: the studio's own palette (`studioTheme`: it styles
//! the studio, which Burrow on the web isn't); provider keys
//! (Worker secrets, which no API writes); the Feed section's changelog,
//! reader order and Background (with judging other blygs' changes,
//! `web_judging.rs`), which ⚙ Reading has; Address book and
//! Errors (not settings the blyg keeps).

use blyg_core::access_ai::{AiFunction, AiModels};
use blyg_core::dictionary::{self, Dictionary, Edit};
use blyg_core::site::{self, ServerExtension};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

use crate::api::{self, ApiError, Request, enc};
use crate::{Burrow, json};

/// A card of a section: its id (the studio's, where it has one), its title
/// (the studio's words) and the settings keys it shows.
pub struct Card {
    pub id: &'static str,
    pub title: &'static str,
    pub keys: &'static [&'static str],
}

/// A section of the sheet, as the studio's Settings page has it.
pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    pub cards: &'static [Card],
}

/// The sheet's sections and cards, in the studio's order
/// (`settings.tsx:303-1163`). A card the web leaves out is in the tests'
/// list with its reason.
pub const SECTIONS: [Section; 8] = [
    Section {
        id: "general",
        title: "General",
        cards: &[
            Card {
                id: "profile",
                title: "Profile",
                keys: &[
                    "siteTitle",
                    "authorName",
                    "authorUrl",
                    "authorBio",
                    "avatarMediaId",
                    "socialAvatar",
                ],
            },
            Card {
                id: "site",
                title: "Site",
                keys: &["siteUrl", "timezone"],
            },
            Card {
                id: "writing",
                title: "Writing",
                keys: &["pickerTyping"],
            },
            Card {
                id: "mode",
                title: "Mode",
                keys: &["defaultVisibility"],
            },
            Card {
                id: "dictionary",
                title: "Dictionary",
                keys: &[],
            },
            Card {
                id: "updates",
                title: "Updates",
                keys: &["updateCheck", "updateFeedUrl"],
            },
            Card {
                id: "video-clips",
                title: "Video clips",
                keys: &["videoClipMb", "videoClipsMax"],
            },
        ],
    },
    Section {
        id: "feed",
        title: "Feed",
        cards: &[Card {
            id: "home-page",
            title: "Home page",
            keys: &["feedOrder", "frontPage", "postsPath"],
        }],
    },
    Section {
        id: "appearance",
        title: "Appearance",
        cards: &[Card {
            id: "theme",
            title: "Theme",
            keys: &["theme", "font", "highlightGeneratedDefault"],
        }],
    },
    Section {
        id: "links",
        title: "Links",
        cards: &[
            Card {
                id: "masthead-menu",
                title: "Masthead menu",
                keys: &["authorLinks"],
            },
            Card {
                id: "main-menu",
                title: "Main menu",
                keys: &[
                    "linksPosition",
                    "linksThreads",
                    "linksExternal",
                    "linksCollections",
                    "linksOpml",
                    "linksBlogroll",
                    "linksBlyggerOrg",
                    "linksBlyggerCom",
                ],
            },
        ],
    },
    Section {
        id: "ai",
        title: "AI",
        cards: &[
            Card {
                id: "ai-tk",
                title: "TK generation",
                keys: &["aiModelTk", "aiStylePrompt"],
            },
            Card {
                id: "ai-changelog",
                title: "Change notes",
                keys: &["aiModelChangelog", "autoChangeNotes"],
            },
            Card {
                id: "ai-changelog-summary",
                title: "Changelog summaries",
                keys: &["changelogSummaryPrompt"],
            },
            Card {
                id: "ai-classify",
                title: "Change classifier",
                keys: &["aiModelClassify", "changeCategoryInNote"],
            },
            Card {
                id: "ai-helpers",
                title: "Text helpers",
                keys: &["aiModelHelpers"],
            },
            Card {
                id: "ai-feed",
                title: "Agentic feed",
                keys: &["aiModelFeed"],
            },
        ],
    },
    Section {
        id: "housekeeping",
        title: "Housekeeping",
        cards: &[Card {
            id: "quote-refresh",
            title: "Quote refresh",
            keys: &["quoteRefresh", "quoteRefreshLimit"],
        }],
    },
    Section {
        id: "network",
        title: "Network",
        cards: &[
            Card {
                id: "responses",
                title: "Responses from other blygs",
                keys: &["showResponsesDefault", "acceptMentions"],
            },
            Card {
                id: "collection-feeds",
                title: "Collection feeds",
                keys: &["hopperFeeds"],
            },
        ],
    },
    Section {
        id: "extensions",
        title: "Extensions",
        cards: &[Card {
            id: "extensions",
            title: "Extensions",
            keys: &["extensions"],
        }],
    },
];

/// How a key this module owns is read from the form and checked.
#[derive(Clone, Copy)]
enum Kind {
    /// One of the choices `choices()` lists under the key.
    Choice,
    /// Free text, compared and sent trimmed.
    Text,
    Bool,
    /// Empty, or an http(s) address.
    Url,
    /// `postsPath`, by the studio's rules.
    Path,
    /// `videoClipMb`: 1 up to the blyg's ceiling.
    ClipMb,
    /// `videoClipsMax`: 0 up to the contract's most.
    ClipsMax,
    /// A model for a function: empty, listed, or the one already set.
    Model(AiFunction),
    /// `frontPage`: empty, or a published thread.
    FrontPage,
    /// `linksThreads`: published threads, in order.
    Threads,
    /// `linksExternal`: `Label | https://…` lines.
    Links,
    /// `extensions`: names the studio compiled in.
    Extensions,
    /// `customTheme`: a palette, as the studio checks it.
    Palette,
    /// `customThemeDark`: a palette, or `null` (no dark companion).
    DarkPalette,
    /// `customThemeName`: one line, at most 40 characters.
    ThemeName,
}

/// The keys this module adds to the sheet (`writing.rs` has the rest).
const KEYS: [(&str, Kind); 31] = [
    ("defaultVisibility", Kind::Choice),
    ("updateCheck", Kind::Bool),
    ("updateFeedUrl", Kind::Url),
    ("videoClipMb", Kind::ClipMb),
    ("videoClipsMax", Kind::ClipsMax),
    ("feedOrder", Kind::Choice),
    ("frontPage", Kind::FrontPage),
    ("postsPath", Kind::Path),
    ("theme", Kind::Choice),
    ("customTheme", Kind::Palette),
    ("customThemeDark", Kind::DarkPalette),
    ("customThemeName", Kind::ThemeName),
    ("font", Kind::Choice),
    ("linksPosition", Kind::Choice),
    ("linksThreads", Kind::Threads),
    ("linksExternal", Kind::Links),
    ("linksCollections", Kind::Bool),
    ("linksOpml", Kind::Bool),
    ("linksBlyggerOrg", Kind::Bool),
    ("linksBlyggerCom", Kind::Bool),
    ("aiModelTk", Kind::Model(AiFunction::Tk)),
    ("aiStylePrompt", Kind::Text),
    ("aiModelChangelog", Kind::Model(AiFunction::Changelog)),
    ("autoChangeNotes", Kind::Bool),
    ("changelogSummaryPrompt", Kind::Text),
    ("aiModelClassify", Kind::Model(AiFunction::Classify)),
    ("aiModelHelpers", Kind::Model(AiFunction::Helpers)),
    ("aiModelFeed", Kind::Model(AiFunction::Feed)),
    ("acceptMentions", Kind::Bool),
    ("hopperFeeds", Kind::Bool),
    ("extensions", Kind::Extensions),
];

/// `pickerTyping`'s choices, in the studio's words (`settings.tsx:413-417`).
pub const PICKER_TYPING: [(&str, &str, &str); 3] = [
    (
        "auto",
        "Automatic",
        "the editor with a mouse, the picker on a touch screen, where it fills the screen",
    ),
    (
        "editor",
        "The editor",
        "keep typing after the brackets; arrow keys and Enter pick",
    ),
    (
        "panel",
        "The picker",
        "the picker opens with its own search box",
    ),
];

/// `defaultVisibility`'s choices, in the studio's words with "post" for
/// "item" (`settings.tsx:1385-1388`; SPEC "Naming").
pub const MODES: [(&str, &str, &str); 2] = [
    (
        "public",
        "Publish mode",
        "public by default, a blog: publishing puts a post on your pages and feed",
    ),
    (
        "private",
        "Notebook mode",
        "private by default, a notebook: versions are yours until you choose to make one public",
    ),
];

/// What the sheet keeps beside the settings: none of it is persisted.
#[derive(Default)]
pub struct SiteState {
    /// `GET /api/ai/models`, once read (`Some(empty)`: the blyg has none).
    ai_models: Option<AiModels>,
    /// `GET /api/dictionary`, once read.
    dictionary: Option<Dictionary>,
    /// The studio's extensions, from its capabilities.
    extensions: Vec<ServerExtension>,
    /// --- ut 0.39 --- The studio's version, from the public `/blyg.json`
    /// (`Some(None)`: read, and it names none).
    studio: Option<Option<String>>,
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn ids_of(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// --- ut 0.39 --- A palette the studio's check passes, as it keeps it
/// (`#rrggbb`, lower-cased), or `null`.
fn checked_palette(v: &Value) -> Value {
    blyg_core::custom_theme::validate(v)
        .ok()
        .and_then(|t| serde_json::to_value(t).ok())
        .unwrap_or(Value::Null)
}

/// `label | url` lines to links (blank lines skipped). A label may hold a
/// `|`: the address is after the last `" | "` (or, with none, after the
/// first `|`), and must be one a reader can follow (http, https, mailto).
pub(crate) fn parse_links(text: &str) -> Result<Vec<blyg_core::AuthorLink>, String> {
    let followable = |u: &str| {
        url::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "mailto"))
    };
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let pair = line.rsplit_once(" | ").or_else(|| line.split_once('|'));
        let Some((label, url)) = pair.map(|(l, u)| (l.trim(), u.trim())) else {
            return Err(wrong_line(n));
        };
        if label.is_empty() || !followable(url) {
            return Err(wrong_line(n));
        }
        out.push(blyg_core::AuthorLink {
            label: label.into(),
            url: url.into(),
        });
    }
    Ok(out)
}

fn wrong_line(n: usize) -> String {
    format!(
        "line {}: write it as  Label | https://… (or mailto:…)",
        n + 1
    )
}

pub(crate) fn links_text(v: Option<&Value>) -> String {
    let links: Vec<blyg_core::AuthorLink> = v
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|l| {
                    Some(blyg_core::AuthorLink {
                        label: l.get("label")?.as_str()?.into(),
                        url: l.get("url")?.as_str()?.into(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    crate::reading::vm::format_links(&links)
}

fn ok_url(s: &str) -> bool {
    url::Url::parse(s)
        .ok()
        .is_some_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}

impl Burrow {
    /// --- ut 0.39 --- The studio's version, where it has been read.
    pub(crate) fn studio_running(&self) -> Option<&str> {
        self.writing.site.studio.as_ref()?.as_deref()
    }

    /// Your published threads with a server id, as (id, title): what can
    /// be the front page or sit in the main menu (the desktop's
    /// `site::published_threads`).
    fn w_published_threads(&self) -> Vec<(String, String)> {
        self.store
            .items()
            .into_iter()
            .filter(|i| i.kind == blyg_core::Kind::Thread && i.status == blyg_core::Status::Public)
            .filter_map(|i| Some((i.server_id.as_ref()?.0.clone(), crate::vm::item_title(&i))))
            .collect()
    }

    /// The compiled extensions, the ones that can be turned on.
    fn w_compiled_extensions(&self) -> Vec<&ServerExtension> {
        self.writing
            .site
            .extensions
            .iter()
            .filter(|e| e.compiled)
            .collect()
    }

    /// Each choice the sheet offers, by key: `[[id, label, hint?], …]`, and
    /// the numbers it shows. What a save may send is checked against it.
    pub(crate) fn w_site_choices(&self, s: &Value) -> Value {
        let three = |o: &[(&str, &str, &str)]| -> Vec<Value> {
            o.iter().map(|(v, l, h)| json!([v, l, h])).collect()
        };
        let mut themes = vec![json!(["auto", "Auto"])];
        themes.extend(site::PRESETS.iter().map(|p| json!([p.id, p.label])));
        // --- custom theme --- offered wherever the blyg keeps one, made
        // here when it has none yet (`web_theme.rs`).
        if s.get("customTheme").is_some() {
            let name = str_of(s, "customThemeName").trim();
            themes.push(json!([
                site::CUSTOM_THEME_ID,
                if name.is_empty() { "Custom" } else { name }
            ]));
        }
        let orders: Vec<site::FeedOrder> = s
            .get("feedOrders")
            .and_then(|o| serde_json::from_value(o.clone()).ok())
            .unwrap_or_else(site::core_feed_orders);
        let feed_orders: Vec<Value> = orders
            .iter()
            .map(|o| {
                let rec = if o.id == site::DEFAULT_FEED_ORDER {
                    " (recommended)"
                } else {
                    ""
                };
                json!([o.id, format!("{}{rec}", o.title), o.description])
            })
            .collect();
        let models = self.writing.site.ai_models.as_ref();
        let mut by_fn = Map::new();
        for f in AiFunction::ALL {
            let mut opts = vec![json!(["", "— none —"])];
            if let Some(m) = models {
                for model in m.for_function(f) {
                    let mut label = m.label_of(&model.id);
                    if let Some(p) = m.unconfigured_provider(&model.id) {
                        label = format!("{label} ({})", p.status());
                    }
                    opts.push(json!([model.id, label]));
                }
            }
            let cur = str_of(s, f.key()).trim();
            if !cur.is_empty() && !opts.iter().any(|o| o[0] == cur) {
                opts.push(json!([cur, format!("{cur} (as set on the blyg)")]));
            }
            by_fn.insert(f.key().into(), Value::Array(opts));
        }
        let clips = blyg_core::video_clips::ClipSettings::from_settings(s).unwrap_or_default();
        let mut out = json!({
            "pickerTyping": three(&PICKER_TYPING),
            "defaultVisibility": three(&MODES),
            "theme": themes,
            "font": site::FONTS.iter().map(|f| json!([f.id, f.label])).collect::<Vec<_>>(),
            "feedOrder": feed_orders,
            "linksPosition": site::LINKS_POSITIONS.iter().map(|(v, l)| json!([v, l])).collect::<Vec<_>>(),
            "threads": self.w_published_threads().into_iter().map(|(id, t)| json!([id, t])).collect::<Vec<_>>(),
            "models": by_fn,
            "modelsKnown": models.is_some(),
            "extensions": self.w_compiled_extensions().iter().map(|e| {
                let (label, about) = site::extension_label(&e.name);
                json!([e.name, label, about])
            }).collect::<Vec<_>>(),
            "clipCeiling": clips.ceiling_mb(),
            "clipsMax": blyg_core::video_clips::CLIPS_MAX,
        });
        // A value the blyg has that Burrow doesn't list (a newer studio's
        // theme, say) stays offered as it is, so the sheet never shows, or
        // saves, another one in its place.
        for k in [
            "pickerTyping",
            "defaultVisibility",
            "theme",
            "font",
            "feedOrder",
            "linksPosition",
        ] {
            let cur = str_of(s, k).trim();
            if let Some(list) = out[k].as_array_mut()
                && !cur.is_empty()
                && !list.iter().any(|o| o[0] == cur)
            {
                list.push(json!([cur, format!("{cur} (as set on the blyg)")]));
            }
        }
        out
    }

    /// The form's values of the keys this module owns: each as the blyg
    /// reports it, `null` where it doesn't.
    pub(crate) fn w_site_fields(&self, s: &Value, f: &mut Map<String, Value>) {
        for (k, kind) in KEYS {
            let v = match (kind, s.get(k)) {
                (_, None) => Value::Null,
                (Kind::Links, Some(v)) => json!(links_text(Some(v))),
                (Kind::Threads | Kind::Extensions, Some(v)) => json!(ids_of(v)),
                // --- ut 0.39 --- the page draws a palette into `style=""`:
                // only one the studio's own check passes gets there.
                (Kind::Palette | Kind::DarkPalette, Some(v)) => checked_palette(v),
                (_, Some(v)) => v.clone(),
            };
            f.insert(k.into(), v);
        }
        // `extensions` as the capabilities say it, where they list any.
        if f.get("extensions").is_some_and(Value::is_null)
            && !self.writing.site.extensions.is_empty()
        {
            let on: Vec<&str> = self
                .writing
                .site
                .extensions
                .iter()
                .filter(|e| e.enabled)
                .map(|e| e.name.as_str())
                .collect();
            f.insert("extensions".into(), json!(on));
        }
    }

    /// The sheet's sections, in the studio's order, each with the cards
    /// the blyg has something for.
    pub(crate) fn w_site_sections(&self, form: &Map<String, Value>, housekeeping: bool) -> Value {
        let has = |c: &Card| -> bool {
            match c.id {
                "dictionary" => self.w_dictionary_served(),
                "quote-refresh" => housekeeping,
                "masthead-menu" => true,
                "extensions" => {
                    !self.w_compiled_extensions().is_empty()
                        && form.get("extensions").is_some_and(|v| !v.is_null())
                }
                _ => c
                    .keys
                    .iter()
                    .any(|k| form.get(*k).is_some_and(|v| !v.is_null())),
            }
        };
        let out: Vec<Value> = SECTIONS
            .iter()
            .filter_map(|s| {
                let cards: Vec<Value> = s
                    .cards
                    .iter()
                    .filter(|c| has(c))
                    .map(|c| json!({ "id": c.id, "title": c.title }))
                    .collect();
                (!cards.is_empty()).then(|| json!({ "id": s.id, "title": s.title, "cards": cards }))
            })
            .collect();
        Value::Array(out)
    }

    /// The keys of a save this module owns that changed: only where `cur`
    /// reports the key, each checked as the studio checks it.
    pub(crate) fn w_site_patch(
        &self,
        cur: &Value,
        form: &Value,
    ) -> Result<Map<String, Value>, String> {
        let choices = self.w_site_choices(cur);
        let listed = |k: &str, v: &str| {
            choices[k]
                .as_array()
                .is_some_and(|a| a.iter().any(|o| o[0] == v))
        };
        let mut out = Map::new();
        for (k, kind) in KEYS {
            let (Some(was), Some(new)) = (cur.get(k), form.get(k)) else {
                continue;
            };
            // A palette as the form had it: one that doesn't pass is none.
            let checked;
            let was = if matches!(kind, Kind::Palette | Kind::DarkPalette) {
                checked = checked_palette(was);
                &checked
            } else {
                was
            };
            if new.is_null() && !matches!(kind, Kind::DarkPalette) {
                continue;
            }
            let text = || new.as_str().unwrap_or_default().trim().to_string();
            let next: Value = match kind {
                Kind::Choice => {
                    let v = text();
                    if !listed(k, &v) {
                        return Err(format!("{k}: “{v}” isn't one of the choices"));
                    }
                    json!(v)
                }
                Kind::Text => json!(text()),
                Kind::Bool => match new.as_bool() {
                    Some(b) => json!(b),
                    None => continue,
                },
                Kind::Url => {
                    let v = text();
                    if !v.is_empty() && !ok_url(&v) {
                        return Err("Release feed: write a full address, https://…".into());
                    }
                    json!(v)
                }
                Kind::Path => {
                    let v = text().to_lowercase();
                    if let Some(e) = site::posts_path_error(&v) {
                        return Err(format!("Address of your latest posts: {e}"));
                    }
                    json!(v)
                }
                Kind::ClipMb | Kind::ClipsMax => {
                    let (lo, hi, what) = match kind {
                        Kind::ClipMb => (
                            1,
                            choices["clipCeiling"].as_u64().unwrap_or(1),
                            "Largest clip (MB)",
                        ),
                        _ => (
                            0,
                            u64::from(blyg_core::video_clips::CLIPS_MAX),
                            "Most clips",
                        ),
                    };
                    let n = new
                        .as_u64()
                        .or_else(|| new.as_str().and_then(|s| s.trim().parse().ok()));
                    match n {
                        Some(n) if (lo..=hi).contains(&n) => json!(n),
                        _ => return Err(format!("{what}: a whole number from {lo} to {hi}")),
                    }
                }
                Kind::Model(f) => {
                    let v = text();
                    let known = self.writing.site.ai_models.is_some();
                    if !v.is_empty() && known && !listed_model(&choices, f, &v) {
                        return Err(format!("{}: “{v}” isn't a model the blyg lists", f.label()));
                    }
                    json!(v)
                }
                Kind::FrontPage => {
                    let v = text();
                    if !v.is_empty() && Some(v.as_str()) != was.as_str() && !listed("threads", &v) {
                        return Err("Front page: choose one of your published threads".into());
                    }
                    json!(v)
                }
                Kind::Threads => {
                    let ids = ids_of(new);
                    let before = ids_of(was);
                    if ids.len() > site::MAX_LINKS {
                        return Err(format!(
                            "The main menu lists at most {} threads",
                            site::MAX_LINKS
                        ));
                    }
                    if let Some(bad) = ids
                        .iter()
                        .find(|i| !before.contains(*i) && !listed("threads", i.as_str()))
                    {
                        return Err(format!(
                            "Main menu: {bad} isn't one of your published threads"
                        ));
                    }
                    json!(ids)
                }
                Kind::Links => {
                    // --- ut 0.39 --- links left as they were aren't read
                    // again: the blyg's own may be ones the form can't read.
                    if text() == links_text(Some(was)).trim() {
                        continue;
                    }
                    let links =
                        parse_links(&text()).map_err(|e| format!("Main menu links, {e}"))?;
                    if links.len() > site::MAX_LINKS {
                        return Err(format!(
                            "The main menu lists at most {} links",
                            site::MAX_LINKS
                        ));
                    }
                    json!(
                        links
                            .iter()
                            .map(|l| json!({ "label": l.label, "url": l.url }))
                            .collect::<Vec<_>>()
                    )
                }
                Kind::Palette | Kind::DarkPalette if new.is_null() => Value::Null,
                Kind::Palette | Kind::DarkPalette => {
                    let what = if matches!(kind, Kind::Palette) {
                        "Custom theme"
                    } else {
                        "Dark companion"
                    };
                    match blyg_core::custom_theme::validate(new) {
                        Ok(t) => serde_json::to_value(t).unwrap_or(Value::Null),
                        Err(e) => return Err(format!("{what}: {e}")),
                    }
                }
                Kind::ThemeName => {
                    let v = text();
                    if let Some(e) = site::theme_name_error(&v) {
                        return Err(e);
                    }
                    json!(v)
                }
                Kind::Extensions => {
                    let mut ids = ids_of(new);
                    ids.sort();
                    ids.dedup();
                    let compiled: Vec<&str> = self
                        .w_compiled_extensions()
                        .iter()
                        .map(|e| e.name.as_str())
                        .collect();
                    if let Some(bad) = ids.iter().find(|i| !compiled.contains(&i.as_str())) {
                        return Err(format!("Extensions: {bad} isn't compiled into this studio"));
                    }
                    let mut before = ids_of(was);
                    before.sort();
                    if ids == before {
                        continue;
                    }
                    json!(ids)
                }
            };
            let same = match kind {
                Kind::Text
                | Kind::Url
                | Kind::Model(_)
                | Kind::FrontPage
                | Kind::Path
                | Kind::ThemeName
                | Kind::Choice => was.as_str().map(str::trim) == next.as_str(),
                _ => *was == next,
            };
            if !same {
                out.insert(k.into(), next);
            }
        }
        custom_theme_whole(cur, &out)?;
        Ok(out)
    }

    /// After a save: what other screens hold of these settings follows
    /// (Responses' accept switch and its site default, Count as read).
    pub(crate) fn w_site_saved(&mut self, v: &Value) {
        self.parity_settings(v); // --- ut 0.38 ---
        if let Some(on) = v.get("acceptMentions").and_then(Value::as_bool) {
            self.wr.accept_mentions = Some(on);
        }
        if let Some(on) = v.get("extensions") {
            let on = ids_of(on);
            for e in &mut self.writing.site.extensions {
                e.enabled = on.contains(&e.name);
            }
        }
    }

    /// The capabilities were read: the studio's extensions.
    pub(crate) fn w_site_capabilities(&mut self, caps: &Value) {
        self.writing.site.extensions = site::parse_extensions(caps);
    }
}

/// --- custom theme --- The look as the save would leave it, checked as
/// one: the custom theme chosen needs its colours, and a dark companion a
/// light palette to pair with (`site::pair_error`). Only when the save
/// touches one of them, so a blyg's own odd state isn't the sheet's to
/// refuse.
fn custom_theme_whole(cur: &Value, out: &Map<String, Value>) -> Result<(), String> {
    const LOOK: [&str; 3] = ["theme", "customTheme", "customThemeDark"];
    if !LOOK.iter().any(|k| out.contains_key(*k)) {
        return Ok(());
    }
    let now = |k: &str| out.get(k).or_else(|| cur.get(k)).cloned();
    let read = |k: &str| now(k).and_then(|v| blyg_core::custom_theme::validate(&v).ok());
    let (light, dark) = (read("customTheme"), read("customThemeDark"));
    if now("theme").as_ref().and_then(Value::as_str) == Some(site::CUSTOM_THEME_ID)
        && light.is_none()
    {
        return Err("The custom theme has no colours yet".into());
    }
    match site::pair_error(light.as_ref(), dark.as_ref()) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn listed_model(choices: &Value, f: AiFunction, id: &str) -> bool {
    choices["models"][f.key()]
        .as_array()
        .is_some_and(|a| a.iter().any(|o| o[0] == id))
}

#[wasm_bindgen]
impl Burrow {
    // ------------------------------------------------------------ AI models

    /// Whether `GET /api/ai/models` has been read (live; the demo has none).
    pub fn w_ai_models_known(&self) -> bool {
        !self.is_live() || self.writing.site.ai_models.is_some()
    }

    /// --- ut 0.39 --- Whether the studio's version has been read (the
    /// demo has no studio to ask).
    pub fn w_studio_known(&self) -> bool {
        !self.is_live() || self.writing.site.studio.is_some()
    }

    /// `GET /blyg.json`'s answer: the studio's version from its
    /// `generator` (`blygger-studio/0.83.0`), as the desktop reads it
    /// (`studio_version`). Any other answer is read as none.
    pub fn w_studio_set(&mut self, status: u16, body: &str) {
        let generator = (status == 200)
            .then(|| serde_json::from_str::<Value>(body).ok())
            .flatten()
            .and_then(|v| {
                v.get("generator")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
        self.writing.site.studio = Some(generator.as_deref().and_then(site::generator_version));
    }

    /// `GET /api/ai/models`'s answer. A blyg without it (404) lists none,
    /// and a model is then typed as the blyg has it.
    pub fn w_ai_models_set(&mut self, status: u16, body: &str) {
        let m = match api::read(status, body, None) {
            Ok(v) => serde_json::from_value::<AiModels>(v).ok(),
            Err(ApiError::NotFound) => None,
            Err(_) => return,
        };
        // A 404 or an answer that doesn't read: nothing listed, and no
        // check against a list.
        self.writing.site.ai_models = m;
    }

    // ------------------------------------------------------------ dictionary

    /// Whether the blyg serves a dictionary (live, its capabilities list
    /// `getDictionary`): the hub's Dictionary row and the card show only
    /// then.
    pub fn w_dictionary_served(&self) -> bool {
        self.is_live() && self.can(dictionary::GET_OPERATION)
    }

    /// The dictionary card: `{served, known, writable, words, sets:
    /// [{source, count, words}]}`.
    pub fn w_dictionary_card(&self) -> String {
        let d = self.writing.site.dictionary.as_ref();
        json(&json!({
            "served": self.w_dictionary_served(),
            "known": d.is_some(),
            "writable": self.is_live() && self.can(dictionary::PUT_OPERATION),
            "words": d.map(|d| d.owner_words().to_vec()).unwrap_or_default(),
            "sets": d.map(|d| d.sources.iter().filter(|s| s.source != dictionary::OWNER).map(|s| json!({
                "source": s.source, "count": s.words.len(), "words": s.words,
            })).collect::<Vec<_>>()).unwrap_or_default(),
        }))
    }

    /// `GET /api/dictionary` (or a `PUT`'s answer): `{n}` (the owner's
    /// words) or `{error}`.
    pub fn w_dictionary_set(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(v) => match dictionary::parse(&v) {
                Some(d) => {
                    let n = d.owner_words().len();
                    self.writing.site.dictionary = Some(d);
                    json(&json!({ "n": n }))
                }
                None => err("The blyg answered without its dictionary"),
            },
            Err(e) => json(&json!({ "error": e.to_json() })),
        }
    }

    /// A change to the dictionary, as one `PUT /api/dictionary/{source}`
    /// from the revision last read: `{add: "words"}` (the author's: several
    /// at once, split on spaces and commas), `{remove: "word"}`, or
    /// `{drop: "source"}` (an installed set's whole list; the page confirms
    /// first). `{req}` or `{error}`.
    pub fn w_dictionary_edit(&self, edit_json: &str) -> String {
        let Ok(e) = serde_json::from_str::<Value>(edit_json) else {
            return err("That change doesn't read");
        };
        if !self.is_live() || !self.can(dictionary::PUT_OPERATION) {
            return err("This sign-in can't change the dictionary");
        }
        if self.offline {
            return err("Changing the dictionary needs a connection");
        }
        let Some(d) = self.writing.site.dictionary.as_ref() else {
            return err("The dictionary hasn't been read yet");
        };
        let (source, words) = if let Some(add) = e.get("add").and_then(Value::as_str) {
            let mut words = d.owner_words().to_vec();
            let new: Vec<&str> = add
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|w| !w.is_empty())
                .collect();
            if new.is_empty() {
                return err("Write a word to add");
            }
            for w in new {
                if let Some(why) = dictionary::word_problem(w) {
                    return err(format!("“{w}” {why}"));
                }
                words = dictionary::apply(&words, &Edit::Add(w.into()));
            }
            (dictionary::OWNER.to_string(), words)
        } else if let Some(w) = e.get("remove").and_then(Value::as_str) {
            (
                dictionary::OWNER.to_string(),
                dictionary::apply(d.owner_words(), &Edit::Remove(w.into())),
            )
        } else if let Some(s) = e.get("drop").and_then(Value::as_str) {
            if s == dictionary::OWNER || !d.sources.iter().any(|x| x.source == s) {
                return err("There's no such set");
            }
            (s.to_string(), vec![])
        } else {
            return err("That change doesn't read");
        };
        json(&json!({ "req": Request {
            method: "PUT",
            path: format!("/api/dictionary/{}", enc(&source)),
            body: Some(dictionary::put_body(&words, d.revision)),
        }}))
    }

    /// The blyg's answer to a change: `{done}`, `{conflict}` (another
    /// device changed it first: read it again and make the change once
    /// more, as the studio does) or `{error}`.
    pub fn w_dictionary_answer(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Err(ApiError::RevisionConflict) => json(&json!({ "conflict": true })),
            Err(e) => json(&json!({ "error": e.to_json() })),
            Ok(v) => match dictionary::parse(&v) {
                Some(d) => {
                    self.writing.site.dictionary = Some(d);
                    json(&json!({ "done": true }))
                }
                None => err("The blyg answered without its dictionary"),
            },
        }
    }
}

fn err(text: impl Into<String>) -> String {
    json(&json!({ "error": { "text": text.into() } }))
}
