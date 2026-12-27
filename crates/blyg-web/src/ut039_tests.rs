//! --- ut 0.39 --- What the user test of Burrow 0.39.0's web app found:
//! a stored palette drawn unchecked, the walk's models and studio version,
//! an untouched walk asking to discard, unchanged links blocking a save,
//! the judging rows, and the theme name counted as the studio counts it.
//! The blyg's settings are written out by hand in contract 7.10's shape
//! (invented values).

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

const WALK_JS: &str = include_str!("../www/setup-walk.js");
const WRITING_JS: &str = include_str!("../www/writing.js");
const READING_JS: &str = include_str!("../www/web-reading.js");
const NET_JS: &str = include_str!("../www/net.js");

/// Every page module that could build a `style=""` from blyg data.
const PAGE_JS: &[(&str, &str)] = &[
    ("writing.js", WRITING_JS),
    ("web-reading.js", READING_JS),
    ("setup-walk.js", WALK_JS),
    ("core.js", include_str!("../www/core.js")),
    ("desk.js", include_str!("../www/desk.js")),
    ("phone.js", include_str!("../www/phone.js")),
    ("hub.js", include_str!("../www/hub.js")),
    ("app.js", include_str!("../www/app.js")),
    ("catch-up.js", include_str!("../www/catch-up.js")),
    ("trash.js", include_str!("../www/trash.js")),
    ("address-book.js", include_str!("../www/address-book.js")),
];

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn cream() -> Value {
    json!({
        "dark": false, "page": "#e9e2d2", "paper": "#f7f2e7", "ink": "#33312c", "inkSoft": "#6d675c",
        "rule": "#ddd5c4", "pencil": "#8a5a2b", "genBg": "#f0e7d4", "genRule": "#d8c39e"
    })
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

/// A studio 0.83 blyg's settings: the sheet's, the walk's and judging's.
fn settings() -> Value {
    let mut s = json!({
        "siteTitle": "Field notes", "authorName": "Sam Example", "authorBio": "", "authorUrl": "",
        "siteUrl": "", "timezone": "Europe/Lisbon",
        "authorLinks": [{ "label": "Home", "url": "https://example.org/" }],
        "avatarMediaId": "", "socialAvatar": true, "pickerTyping": "auto",
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
        "defaultVisibility": "public", "setup": "pending", "setupSeenVersion": "",
        "theme": "auto", "customTheme": null, "customThemeDark": null,
        "customThemeName": "",
    });
    let more = json!({
        "font": "book", "changelogDisplay": "latest",
        "feedOrder": "pace-layered", "frontPage": "", "postsPath": "posts",
        "linksPosition": "top", "linksExternal": [],
        "readerOrder": "pace-layered", "readerMarkRead": "opened",
        "readerChangelogDisplay": "latest", "agenticTitle": "",
        "aiModel": "", "aiModelTk": "", "aiStylePrompt": "", "aiModelChangelog": "",
        "autoChangeNotes": false, "aiModelClassify": "", "changeCategoryInNote": true,
        "aiModelHelpers": "", "aiModelFeed": "",
        "acceptMentions": true, "updateCheck": true, "updateFeedUrl": "", "hopperFeeds": false,
        "quoteRefresh": "manual", "quoteRefreshLimit": 25,
        "bgModelImported": false, "bgInstruction": "", "bgFlagDisagreement": true,
        "backgroundRules": {},
        "defaults": { "siteTitle": "blyg.example.com", "timezone": "", "quoteRefresh": "manual" },
    });
    if let (Value::Object(a), Value::Object(b)) = (&mut s, more) {
        a.extend(b);
    }
    s
}

fn live(s: &Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded(
        "capabilities",
        &caps(&["setReadingPlacement", "listRefreshRuns"]),
    );
    b.w_set_settings(&s.to_string());
    b.wr_loaded("settings", &s.to_string());
    b
}

fn form(b: &Burrow) -> Value {
    v(b.w_settings_form())["form"].clone()
}

fn save(b: &mut Burrow, f: &Value) -> Value {
    v(b.w_settings_save(&f.to_string()))
}

// ------------------------------------------------------------ 1. the palette

#[test]
fn a_stored_palette_that_isnt_one_never_reaches_the_form() {
    let mut s = settings();
    let mut bad = cream();
    bad["page"] = json!("red;background-image:url(https://evil.example/x)");
    s["theme"] = json!("custom");
    s["customTheme"] = bad.clone();
    s["customThemeDark"] = bad;
    let mut b = live(&s);
    let f = form(&b);
    assert_eq!(f["customTheme"], Value::Null, "{f}");
    assert_eq!(f["customThemeDark"], Value::Null, "{f}");
    // Saved untouched, nothing is sent: not even a cleared dark half.
    let r = save(&mut b, &f);
    assert!(r["nothing"].is_string(), "{r}");
}

#[test]
fn a_stored_palette_reaches_the_form_as_the_studio_keeps_it() {
    let mut s = settings();
    let mut upper = cream();
    upper["ink"] = json!("#33312C");
    s["theme"] = json!("custom");
    s["customTheme"] = upper;
    let mut b = live(&s);
    let f = form(&b);
    assert_eq!(f["customTheme"], cream(), "lower-cased, as validated");
    assert!(save(&mut b, &f)["nothing"].is_string());
}

/// Each `${…}` inside a `style="…"` the page builds.
fn style_holes(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(i) = rest.find("style=\"") {
        rest = &rest[i + 7..];
        let end = rest.find('"').unwrap_or(rest.len());
        let attr = &rest[..end];
        let mut a = attr;
        while let Some(j) = a.find("${") {
            a = &a[j + 2..];
            let mut depth = 1;
            let mut k = 0;
            for (n, c) in a.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    k = n;
                    break;
                }
            }
            out.push(a[..k].trim().to_string());
            a = &a[k..];
        }
        rest = &rest[end..];
    }
    out
}

#[test]
fn a_style_built_from_blyg_data_takes_only_a_checked_colour() {
    // `esc` stops HTML, not CSS: `red;background-image:url(…)` survives it.
    // A hole in a style is a colour through `hex` (#rrggbb or nothing), or
    // a choice between two literals.
    let literal_choice = |e: &str| {
        let parts: Vec<&str> = e.split(['?', ':']).map(str::trim).collect();
        parts.len() == 3
            && parts[1..]
                .iter()
                .all(|p| p.len() >= 2 && p.starts_with('\'') && p.ends_with('\''))
    };
    let mut bad = Vec::new();
    for (name, src) in PAGE_JS {
        for hole in style_holes(src) {
            let ok = (hole.starts_with("hex(") && hole.ends_with(')')) || literal_choice(&hole);
            if !ok {
                bad.push(format!("{name}: ${{{hole}}}"));
            }
        }
    }
    assert!(bad.is_empty(), "styles from unchecked values: {bad:#?}");
    assert!(
        WRITING_JS.contains("const hex = (c) => (/^#[0-9a-f]{6}$/i.test(c ?? '') ? c : '');"),
        "writing.js's `hex`"
    );
    // The scan sees the hole that shipped.
    assert_eq!(
        style_holes("x style=\"background:${esc(p.page)};y\""),
        ["esc(p.page)"]
    );
}

// ------------------------------------------------------------ 2. the walk's models

#[test]
fn the_walk_reads_the_models_before_it_opens() {
    let models = WALK_JS
        .find("if (!S.B.w_ai_models_known()) reads.push(call('GET', '/api/ai/models')")
        .expect("setup-walk.js reads /api/ai/models when they aren't known");
    let open = WALK_JS.find("S.B.w_setup_open(").unwrap();
    assert!(models < open, "the models are read before the walk opens");
}

// ------------------------------------------------------------ 3. the studio's version

#[test]
fn the_studio_version_is_read_from_blyg_json() {
    let mut s = settings();
    s["setup"] = json!("done");
    s["setupSeenVersion"] = json!("0.72.0");
    let mut b = live(&s);
    assert!(!b.w_studio_known(), "live, not read yet");
    b.w_studio_set(200, r#"{"generator":"blygger-studio/0.80.0","title":"x"}"#);
    assert!(b.w_studio_known());
    // A skip writes the studio's own version, not one ahead of it.
    let r = v(b.w_setup_dismiss());
    assert_eq!(r["req"]["body"]["setupSeenVersion"], "0.80.0", "{r}");
    let view = v(b.w_setup_open(true, ""));
    assert_eq!(view["title"], "What’s new in 0.80.0", "{view}");
    // An answer without one is known, and none.
    let mut b = live(&s);
    b.w_studio_set(404, "");
    assert!(b.w_studio_known());
    let r = v(b.w_setup_dismiss());
    assert_eq!(
        r["req"]["body"]["setupSeenVersion"],
        blyg_core::setup_walk::HORIZON
    );
    // The demo has no studio to ask.
    assert!(Burrow::new(NOW, None).w_studio_known());
}

#[test]
fn blyg_json_is_read_same_origin_through_the_one_door() {
    assert!(
        NET_JS.contains("export const blygJson = () => send('GET', '/blyg.json');"),
        "a fixed same-origin path, through net.js `send`"
    );
    let read = WALK_JS
        .find("S.B.w_studio_set(")
        .expect("the walk reads the studio's version");
    assert!(read < WALK_JS.find("S.B.w_setup_open(").unwrap());
    let dismiss = WALK_JS.find("export async function dismissWalk").unwrap();
    assert!(
        WALK_JS[dismiss..].contains("await studioRead();"),
        "the banner's dismiss knows the version too"
    );
}

// ------------------------------------------------------------ 4. an untouched walk

#[test]
fn an_untouched_walk_has_nothing_to_discard() {
    let mut s = settings();
    s["timezone"] = json!("");
    let mut b = live(&s);
    let view = v(b.w_setup_open(false, "Europe/Paris"));
    let draft = view["draft"].clone();
    // Seeded as the studio seeds a new blyg: quote refresh on, the
    // device's zone.
    assert_eq!(draft["timezone"], "Europe/Paris");
    assert_eq!(draft["quoteRefresh"], "daily");
    let st = v(b.w_setup_state(&draft.to_string()));
    assert_eq!(st["any"], true, "the seeds are written: {st}");
    assert_eq!(st["edited"], false, "but nothing was touched: {st}");
    let mut d = draft.clone();
    d["acceptMentions"] = json!(false);
    assert_eq!(v(b.w_setup_state(&d.to_string()))["edited"], true);
    assert!(WALK_JS.contains("ask: () => !done && state().edited && ask(),"));
    assert!(WALK_JS.contains("fin.textContent = st.edited ? 'Save and finish' : 'Finish';"));
}

#[test]
fn whats_new_seeds_no_zone_it_doesnt_show() {
    let mut s = settings();
    s["timezone"] = json!("");
    s["setup"] = json!("done");
    s["setupSeenVersion"] = json!("0.72.0");
    let mut b = live(&s);
    b.w_studio_set(404, "");
    let view = v(b.w_setup_open(true, "Europe/Paris"));
    assert_eq!(view["whatsNew"], true);
    assert_eq!(view["draft"]["timezone"], "", "{view}");
    let r = v(b.w_setup_finish(&view["draft"].to_string(), true));
    assert!(r["req"]["body"].get("timezone").is_none(), "{r}");
}

// ------------------------------------------------------------ 5. links

#[test]
fn unchanged_links_the_parser_cant_read_dont_block_a_save() {
    let mut s = settings();
    s["authorLinks"] = json!([{ "label": "", "url": "https://example.org/" }]);
    s["linksExternal"] = json!([{ "label": "", "url": "https://example.org/x" }]);
    let mut b = live(&s);
    let f = form(&b);
    let r = save(&mut b, &f);
    assert!(r["nothing"].is_string(), "{r}");
    // Something else changed: still only that.
    let mut f2 = f.clone();
    f2["siteTitle"] = json!("Other notes");
    let r = save(&mut b, &f2);
    assert_eq!(
        r["req"]["body"],
        json!({ "siteTitle": "Other notes" }),
        "{r}"
    );
    // The walk finishes too.
    let view = v(b.w_setup_open(false, ""));
    let r = v(b.w_setup_finish(&view["draft"].to_string(), true));
    assert!(r.get("error").is_none(), "{r}");
}

#[test]
fn a_label_may_hold_a_bar() {
    let mut s = settings();
    s["authorLinks"] = json!([{ "label": "Me | elsewhere", "url": "https://example.org/" }]);
    let mut b = live(&s);
    let mut f = form(&b);
    assert_eq!(f["links"], "Me | elsewhere | https://example.org/");
    assert!(save(&mut b, &f)["nothing"].is_string());
    f["links"] = json!("Me | elsewhere | https://example.org/\nA|B | https://example.org/ab");
    let r = save(&mut b, &f);
    assert_eq!(
        r["req"]["body"]["authorLinks"],
        json!([
            { "label": "Me | elsewhere", "url": "https://example.org/" },
            { "label": "A|B", "url": "https://example.org/ab" },
        ]),
        "{r}"
    );
    f["links"] = json!("Me | elsewhere | https://example.org/\nnot a link");
    assert!(save(&mut b, &f)["error"].is_object());
}

// ------------------------------------------------------------ 6. the instruction

fn judging(instruction: &str, flag: Option<bool>, model: &str, on: bool) -> Burrow {
    let mut s = settings();
    s["aiModelClassify"] = json!(model);
    s["bgModelImported"] = json!(on);
    s["bgInstruction"] = json!(instruction);
    match flag {
        Some(f) => s["bgFlagDisagreement"] = json!(f),
        None => {
            s.as_object_mut().unwrap().remove("bgFlagDisagreement");
        }
    }
    live(&s)
}

#[test]
fn the_instruction_is_held_to_the_studios_limit_and_sent_only_when_changed() {
    let b = judging("Typos are typos", Some(true), "acme/judge", true);
    // An instruction as it is: nothing to send.
    let r = v(b.wr_bg_judge("bgInstruction", "\"  Typos are typos \""));
    assert!(r["nothing"].is_string(), "{r}");
    // The studio counts UTF-16 units of the trimmed text (api.ts:1092).
    let long = "😀".repeat(251);
    let r = v(b.wr_bg_judge("bgInstruction", &json!(long).to_string()));
    assert!(r["error"].as_str().unwrap().contains("500"), "{r}");
    let ok = "😀".repeat(250);
    let r = v(b.wr_bg_judge("bgInstruction", &json!(ok).to_string()));
    assert!(r["req"].is_object(), "{r}");
    assert_eq!(v(b.wr_bg_judging())["max"], 500);
    assert!(READING_JS.contains("maxlength=\"${j.max}\""));
    // What was typed stays across a redraw.
    assert!(READING_JS.contains("${esc(bgDraft ?? j.text)}"));
}

#[test]
fn the_studios_key_names_keep_their_case() {
    let e = v(Burrow::api_error(
        400,
        r#"{"code":"invalid-input","message":"bgInstruction is at most 500 characters"}"#,
    ));
    assert_eq!(e["text"], "bgInstruction is at most 500 characters", "{e}");
    let e = v(Burrow::api_error(
        400,
        r#"{"code":"invalid-input","message":"invalid url"}"#,
    ));
    assert_eq!(e["text"], "Invalid url");
}

#[test]
fn the_flag_row_shows_only_where_the_blyg_reports_it() {
    let b = judging("Typos are typos", None, "acme/judge", true);
    let j = v(b.wr_bg_judging());
    assert_eq!(j["flag"], false, "{j}");
    assert_eq!(j["flagOffered"], false, "{j}");
    assert!(v(b.wr_bg_judge("bgFlagDisagreement", "false"))["error"].is_string());
    // Reported, it is offered while an instruction is open, shown while
    // one is written (the page shows it as one is typed).
    let b = judging("", Some(true), "acme/judge", true);
    let j = v(b.wr_bg_judging());
    assert_eq!(j["flagOffered"], true, "{j}");
    assert_eq!(j["flag"], false, "{j}");
    // Without Background served, none of it can be written.
    let mut s = settings();
    s["aiModelClassify"] = json!("acme/judge");
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&[]));
    b.w_set_settings(&s.to_string());
    b.wr_loaded("settings", &s.to_string());
    assert!(v(b.wr_bg_judge("bgModelImported", "true"))["error"].is_string());
}

#[test]
fn a_switch_that_is_on_can_be_turned_off() {
    // On, with the classifier since removed: still switchable, to off.
    let b = judging("", Some(true), "", true);
    let j = v(b.wr_bg_judging());
    assert_eq!(j["canJudge"], false);
    assert_eq!(j["enabled"], true, "{j}");
    assert!(v(b.wr_bg_judge("bgModelImported", "false"))["req"].is_object());
    assert!(READING_JS.contains("${j.enabled ? '' : 'disabled'}"));
    // One write at a time per switch.
    assert!(READING_JS.contains("if (judgeBusy.has(key)) return;"));
}

// ------------------------------------------------------------ 7. the theme's name

#[test]
fn a_themes_name_is_counted_as_the_studio_counts_it() {
    // themes.ts themeNameError: `name.length`, UTF-16 units.
    let wide = "😀".repeat(21); // 21 characters, 42 units
    assert!(blyg_core::site::theme_name_error(&wide).is_some());
    assert!(blyg_core::site::theme_name_error(&"😀".repeat(20)).is_none());
    let shared = json!({ "name": wide, "light": cream() }).to_string();
    assert!(blyg_core::custom_theme::parse_shared(&shared).is_err());
}

// ------------------------------------------------------------ 8, 9 and the nits

#[test]
fn the_walks_asks_keep_the_keys_and_the_edits() {
    // Esc on the ask puts the keys back in the walk, as Keep editing does.
    assert!(WALK_JS.contains("if (!a.hidden) { keepEditing(); return true; }"));
    // Walk through everything asks before it drops an edit.
    assert!(WALK_JS.contains(
        "case 'all': if (state().edited) { afterDiscard = () => openWalk(); ask(); break; } closeSheet(); openWalk(); break;"
    ));
    // The first control a step's keys go to is a radio group's checked one.
    assert!(WALK_JS.contains("const first = () => {"));
    // The Settings sheet: Discard changes, then the walk it was asked for.
    assert!(WRITING_JS.contains("afterDiscard = 'walk'; askDiscard(); return;"));
}

#[test]
fn a_step_with_no_rows_isnt_shown() {
    let mut s = settings();
    s.as_object_mut().unwrap().remove("feedOrder");
    let mut b = live(&s);
    let view = v(b.w_setup_open(false, ""));
    let ids: Vec<&str> = view["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|st| st["id"].as_str().unwrap())
        .collect();
    assert!(!ids.contains(&"feed"), "{ids:?}");
    // A key the blyg doesn't report isn't named as set elsewhere either.
    let mut s = settings();
    s.as_object_mut().unwrap().remove("hopperFeeds");
    let mut b = live(&s);
    let view = v(b.w_setup_open(false, ""));
    for st in view["steps"].as_array().unwrap() {
        for e in st["elsewhere"].as_array().unwrap() {
            assert!(
                !e.as_str()
                    .unwrap()
                    .contains(blyg_core::setup_walk::label("hopperFeeds")),
                "{st}"
            );
        }
    }
}

#[test]
fn the_theme_card_sends_a_palette_only_for_a_custom_look() {
    assert!(WRITING_JS.contains(
        "if (look?.light && ($('#ws-theme', s)?.value === 'custom' || f.customTheme) && (look.light !== lookSeed || look.dark || look.name)) {"
    ));
    // Custom with no palette yet: the editor starts from a preset.
    assert!(WRITING_JS.contains(
        "if (look && f.theme === 'custom' && !look.light) look.light = J(S.B.w_theme_preset('paper'));"
    ));
    // A new paste clears the last import's error.
    assert!(WRITING_JS.contains("if (t.id === 'ws-themeImport') { const er = $('#ws-themeErr', host); if (er) er.hidden = true; return; }"));
}
