//! The 0.38.0 web user test's findings (stream C): a Settings save that
//! failed silently for a screen reader, clips the studio takes that Burrow
//! refused (an iPhone's `.mov`) and ones it takes that the studio refuses
//! (`.mkv`, `.3gp`), the Settings sheet losing edits and focus, a
//! Dictionary row with no dictionary, Signals pointing at arrows the web
//! hasn't got, spoken names that read their glyphs, and words the studio
//! has since changed. Driven as `www/*.js` drives it; the page's own files
//! are read where the fault is in them.

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";
const MB: f64 = 1024.0 * 1024.0;

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

/// The www file `name`, as served.
fn www(name: &str) -> String {
    std::fs::read_to_string(format!("{}/www/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Every page file: the scripts and the page.
fn page_files() -> Vec<(String, String)> {
    let dir = format!("{}/www", env!("CARGO_MANIFEST_DIR"));
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".js") || n.ends_with(".html"))
        .map(|n| {
            let text = www(&n);
            (n, text)
        })
        .collect();
    out.sort();
    out
}

fn settings() -> Value {
    json!({
        "siteTitle": "Field notes", "authorName": "Sam Example", "authorBio": "", "authorUrl": "",
        "siteUrl": "", "timezone": "", "authorLinks": [{ "label": "Home", "url": "https://example.org/" }],
        "avatarMediaId": "", "socialAvatar": true, "pickerTyping": "auto",
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
        "defaultVisibility": "public", "videoClipMb": 7, "videoClipsMax": 100,
        "videoClipMbCeiling": 49, "acceptMentions": true, "readerMarkRead": "opened",
        "extensions": [],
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

/// A live blyg whose settings have been read (by the sheet and the
/// reading screens alike).
fn live() -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&["getDictionary"]));
    b.w_set_settings(&settings().to_string());
    b.wr_loaded("settings", &settings().to_string());
    b
}

fn why(p: &Value) -> &str {
    assert_eq!(p["plan"], "refuse", "{p}");
    p["why"].as_str().unwrap()
}

// ---------------------------------------------------------------- B6

/// An error line is a live region, so a screen reader hears it: a
/// `<p>` (or `<div>`) drawn with an error class (`w-err`, `wr-error`,
/// `bad`) has `role="alert"` or `aria-live`, in every page file.
#[test]
fn every_error_line_is_a_live_region() {
    let mut bare = vec![];
    for (name, text) in page_files() {
        for (at, _) in text.match_indices('<') {
            let rest = &text[at + 1..];
            if !(rest.starts_with("p ") || rest.starts_with("div ")) {
                continue;
            }
            let Some(end) = rest.find('>') else { continue };
            let tag = &rest[..end];
            let Some(c) = tag.find("class=\"") else {
                continue;
            };
            let class = &tag[c + 7..];
            let class = &class[..class.find('"').unwrap_or(class.len())];
            let error = class
                .split(|ch: char| ch.is_whitespace())
                .any(|k| matches!(k, "w-err" | "wr-error" | "bad"));
            if error && !tag.contains("role=\"alert\"") && !tag.contains("aria-live=") {
                bare.push(format!("{name}: <{tag}>"));
            }
        }
    }
    assert!(
        bare.is_empty(),
        "error lines a screen reader doesn't hear:\n{}",
        bare.join("\n")
    );
}

/// The scan sees the line the tester found: the Settings sheet's.
#[test]
fn the_settings_sheets_error_line_is_an_alert() {
    let w = www("writing.js");
    assert!(
        w.contains(r#"<p class="w-err" id="ws-err" role="alert" hidden></p>"#),
        "#ws-err is an alert"
    );
    // The dictionary's own failure is an error line too.
    assert!(
        !w.contains(r#"<p class="w-muted">The dictionary didn’t load"#),
        "the dictionary's failure is said as an error"
    );
}

// ---------------------------------------------------------------- I14: clips

/// A box: its 32-bit size, its type, its body.
fn qt_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(kind);
    b.extend_from_slice(body);
    b
}

/// An iPhone's `.mov`: `ftyp qt  `, then `moov` with one video track whose
/// first sample entry is `codec`.
fn mov(codec: &[u8; 4]) -> Vec<u8> {
    let mut hdlr = vec![0u8; 8];
    hdlr.extend_from_slice(b"vide");
    hdlr.extend_from_slice(&[0u8; 12]);
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stsd.extend_from_slice(&qt_box(codec, &[0u8; 8]));
    let minf = qt_box(b"minf", &qt_box(b"stbl", &qt_box(b"stsd", &stsd)));
    let mdia = qt_box(b"mdia", &[qt_box(b"hdlr", &hdlr), minf].concat());
    let moov = qt_box(b"moov", &qt_box(b"trak", &mdia));
    [
        qt_box(b"ftyp", b"qt  \0\0\0\0qt  "),
        qt_box(b"mdat", &[0u8; 32]),
        moov,
    ]
    .concat()
}

/// Studio `clip-check.ts:94-106`: a QuickTime file is checked for clips
/// on and its size first, then read whole and its boxes walked: H.264 goes
/// up as `.mp4`, HEVC and the rest are refused in the studio's words.
#[test]
fn an_iphone_mov_goes_up_as_mp4_after_its_boxes_are_read() {
    let b = live();
    let h264 = mov(b"avc1");
    // The first bytes alone can't say: the page reads the file whole.
    let p = v(b.w_clip_plan(
        "video/quicktime",
        "IMG_0001.MOV",
        h264.len() as f64,
        &h264[..64],
    ));
    assert_eq!(p["plan"], "whole", "{p}");
    let p = v(b.w_clip_quicktime("IMG_0001.MOV", &h264));
    assert_eq!(
        p,
        json!({ "plan": "clip", "mime": "video/mp4", "ext": "mp4" })
    );
    // No type from the browser, a `.mov` name: QuickTime too.
    let p = v(b.w_clip_plan("", "walk.mov", 1000.0, &h264[..64]));
    assert_eq!(p["plan"], "whole", "{p}");
    // HEVC is refused with the way out.
    let p = v(b.w_clip_quicktime("IMG_0002.MOV", &mov(b"hvc1")));
    assert!(why(&p).contains("Most Compatible"), "{p}");
    let p = v(b.w_clip_quicktime("IMG_0003.MOV", b"not boxes"));
    assert_eq!(
        why(&p),
        "IMG_0003.MOV is a QuickTime file whose video the studio can't read. Convert it to \
         MP4 first."
    );
    // Too big, or clips off: said before the file is read whole.
    let p = v(b.w_clip_plan("video/quicktime", "big.mov", 9.0 * MB, &h264[..64]));
    assert!(why(&p).contains("at most 7 MB"), "{p}");
    // The picker offers QuickTime, as the studio's does.
    assert!(Burrow::w_upload_accept().contains("video/quicktime"));
    assert!(Burrow::w_upload_accept().contains(".mov"));
    // The page reads it whole when asked to.
    let w = www("writing.js");
    assert!(
        w.contains("plan.plan === 'whole'") && w.contains("w_clip_quicktime("),
        "writing.js reads a QuickTime file whole and asks again"
    );
}

/// Studio `clip-check.ts:85-88`: only MP4 and WebM (and QuickTime, looked
/// into) go up; Matroska and 3GP are refused, not renamed.
#[test]
fn mkv_and_3gp_are_refused_as_the_studio_refuses_them() {
    let b = live();
    let ebml = [0x1a, 0x45, 0xdf, 0xa3, 0, 0, 0, 0, 0, 0, 0, 0];
    let p = v(b.w_clip_plan("video/x-matroska", "walk.mkv", 1000.0, &ebml));
    assert_eq!(
        why(&p),
        "walk.mkv can't be attached (video/x-matroska): images (PNG, JPEG, GIF, WebP, SVG) \
         and MP4 or WebM clips can."
    );
    let mut g3 = vec![0, 0, 0, 0x18];
    g3.extend_from_slice(b"ftyp3gp4\0\0\0\0");
    let p = v(b.w_clip_plan("video/3gpp", "clip.3gp", 1000.0, &g3));
    assert!(why(&p).contains("(video/3gpp)"), "{p}");
    // No type from the browser: the name says.
    let p = v(b.w_clip_plan("", "walk.mkv", 1000.0, &ebml));
    assert!(why(&p).contains("(.mkv)"), "{p}");
    // An MP4 and a WebM still go.
    let mut mp4 = vec![0, 0, 0, 0x18];
    mp4.extend_from_slice(b"ftypisom\0\0\x02\0");
    assert_eq!(
        v(b.w_clip_plan("video/mp4", "a.mp4", 1000.0, &mp4))["plan"],
        "clip"
    );
    assert_eq!(
        v(b.w_clip_plan("video/webm", "a.webm", 1000.0, &ebml))["plan"],
        "clip"
    );
}

/// A clip attached before the settings were read is told they're still
/// loading, not that the blyg needs studio 0.81.
#[test]
fn a_clip_before_the_settings_load_is_told_so() {
    let b = Burrow::new_live(NOW, None, None, BASE);
    let mut mp4 = vec![0, 0, 0, 0x18];
    mp4.extend_from_slice(b"ftypisom\0\0\x02\0");
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", MB, &mp4));
    let w = why(&p);
    assert!(!w.contains("0.81"), "{w}");
    assert!(w.contains("Settings are still loading"), "{w}");
}

// ---------------------------------------------------------------- I14: Dictionary

/// The hub's Dictionary row shows only where a dictionary is served, and
/// opening it puts the focus on its card, not on Site title.
#[test]
fn the_dictionary_row_shows_only_where_one_is_served() {
    let b = live();
    assert!(b.w_dictionary_served());
    let demo = Burrow::new(NOW, None);
    assert!(!demo.w_dictionary_served());
    let mut none = Burrow::new_live(NOW, None, None, BASE);
    none.wr_loaded("capabilities", &caps(&[]));
    assert!(!none.w_dictionary_served());
    let hub = www("hub.js");
    let row = hub
        .lines()
        .find(|l| l.contains("row('dictionary'"))
        .expect("the row");
    assert!(
        row.contains("S.B.w_dictionary_served()"),
        "the row is gated: {row}"
    );
    let w = www("writing.js");
    assert!(
        w.contains("focus: section === 'dictionary' ? '#ws-card-dictionary'"),
        "the sheet opened on the dictionary focuses its card"
    );
    assert!(
        w.contains(r#"id="ws-card-${esc(c.id)}" tabindex="-1""#),
        "a card can take the focus"
    );
}

/// After Add or Remove the dictionary is drawn again; the focus goes back
/// to the field, or to the next word's Remove.
#[test]
fn the_dictionary_keeps_the_focus_after_an_edit() {
    let w = www("writing.js");
    assert!(
        w.contains("function drawDictionary({ focus } = {})"),
        "drawDictionary takes where the focus goes"
    );
    assert!(
        w.contains(
            "dictionaryEdit({ add: $('#ws-dictWord')?.value || '' }, { focus: '#ws-dictWord' })"
        ),
        "Add keeps the focus in the field"
    );
    assert!(
        w.contains("dictionaryEdit({ remove: b.dataset.word }, { focus: nextRemove(b) })"),
        "Remove moves it to the next word"
    );
    // Show and Hide say whether the list is open.
    assert!(
        w.contains(r#"data-dict="show" data-source="${esc(x.source)}" aria-expanded="false""#),
        "Show starts closed"
    );
    assert!(w.contains("b.setAttribute('aria-expanded', String(!l.hidden))"));
}

// ---------------------------------------------------------------- I14: the Settings sheet

/// Whether the sheet holds an unsaved change: what Save would send.
#[test]
fn the_sheet_knows_when_it_holds_changes() {
    let mut b = live();
    let f = v(b.w_settings_form())["form"].clone();
    assert!(!b.w_settings_changed(&f.to_string()));
    let mut g = f.clone();
    g["siteTitle"] = json!("Other notes");
    assert!(b.w_settings_changed(&g.to_string()));
    // Asking changes nothing: Save still sends it.
    assert!(v(b.w_settings_save(&g.to_string()))["req"].is_object());
    // A form that doesn't read is a change not to lose.
    assert!(b.w_settings_changed("{"));
}

/// A scrim tap or Esc asks first when anything changed; both modals keep
/// Tab inside (core.js `trapTab`, judged by oracles/trap.oracle.mjs).
#[test]
fn the_sheet_asks_before_losing_edits_and_keeps_tab_inside() {
    let w = www("writing.js");
    assert!(
        w.contains("$('#w-scrim').addEventListener('click', () => tryClose());"),
        "a scrim tap asks"
    );
    assert!(
        w.contains(
            "if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); tryClose(); }"
        ),
        "Esc asks"
    );
    assert!(w.contains("ask: () => S.B.w_settings_changed(JSON.stringify(formNow()))"));
    assert!(w.contains("Discard changes"), "the ask's way out");
    assert!(w.contains("Keep editing"), "the ask's way back");
    assert!(w.contains("trapTab(e, s)"), "the Settings sheet traps Tab");
    let r = www("web-reading.js");
    assert!(
        r.contains("trapTab(e, $('.wr-box', p))"),
        "the panel traps Tab"
    );
    let t = www("core.js");
    assert!(t.contains("export function tabStop("));
    assert!(t.contains("export function trapTab("));
}

/// A busy button stays focusable (`aria-disabled`, refused by its
/// handler): a `disabled` one drops the focus to the page.
#[test]
fn busy_buttons_keep_the_focus() {
    let cr = www("count-read.js");
    assert!(!cr.contains("s.busy ? 'disabled'"), "count-read.js");
    assert!(cr.contains("aria-disabled=\"${s.busy}\""), "count-read.js");
    assert!(
        cr.contains("if (s.busy) return;"),
        "a busy choice is refused"
    );
    let ab = www("address-book.js");
    assert!(!ab.contains("s.busy ? 'disabled'"), "address-book.js");
    assert!(
        ab.contains("aria-disabled=\"${!!s.busy}\""),
        "address-book.js"
    );
    assert!(ab.contains("if (s.busy) return;"), "a busy add is refused");
}

/// Responses and Count as read save a setting on their own; the sheet's
/// copy follows, so it neither shows nor sends the old value. A save in
/// the sheet is followed by those screens too.
#[test]
fn settings_saved_elsewhere_reach_the_sheet() {
    let mut b = live();
    assert_eq!(v(b.w_settings_form())["form"]["acceptMentions"], true);
    b.wr_do("accept_mentions", r#"{"on":false}"#, NOW);
    b.wr_done(
        "accept_mentions",
        r#"{"on":false}"#,
        200,
        r#"{"acceptMentions":false}"#,
        NOW,
    );
    assert_eq!(v(b.w_settings_form())["form"]["acceptMentions"], false);
    // The other fields are kept.
    assert_eq!(v(b.w_settings_form())["form"]["siteTitle"], "Field notes");
    let mut s = settings();
    s["readerMarkRead"] = json!("never");
    s["acceptMentions"] = json!(false);
    b.cr_choose("never");
    b.cr_answer(200, &s.to_string());
    assert_eq!(b.w_settings()["readerMarkRead"], "never");
    // A save in the sheet reaches Count as read and Responses' default.
    let mut s = settings();
    s["readerMarkRead"] = json!("seen");
    s["showResponsesDefault"] = json!(true);
    b.w_settings_answer(200, &s.to_string(), BASE);
    assert_eq!(v(b.cr_view())["value"], "seen");
    assert_eq!(b.parity.show_responses_default, Some(true));
}

// ---------------------------------------------------------------- I14: Signals

/// The web marks "more like this" with 👍 on a post you're reading: no
/// trend arrows.
#[test]
fn signals_empty_text_names_what_the_web_has() {
    for view in ["liked", "disliked"] {
        let text = crate::parity::signals::empty_for(view);
        assert!(!text.contains("trend arrows"), "{text}");
        assert!(text.contains("More like this") || text.contains("Less like this"));
    }
}

/// Signals' tabs control a tab panel.
#[test]
fn signals_tabs_have_a_panel() {
    let s = www("signals.js");
    assert!(
        s.contains(r#"aria-controls="sig-panel""#),
        "a tab names its panel"
    );
    assert!(
        s.contains(r#"id="sig-tab-${esc(t.key)}""#),
        "a tab has an id"
    );
    assert!(
        s.contains(r#"<div role="tabpanel" id="sig-panel" aria-labelledby="sig-tab-${esc(s.view)}" tabindex="0">"#),
        "the list is the panel"
    );
}

/// Count as read's choices are a named radio group.
#[test]
fn count_as_reads_radios_are_a_named_group() {
    let cr = www("count-read.js");
    assert!(
        cr.contains(r#"role="radiogroup" aria-labelledby="cr-legend""#),
        "{cr}"
    );
    assert!(cr.contains(r#"<legend id="cr-legend">"#));
}

// ---------------------------------------------------------------- I14: spoken names

/// Whether `c` is a glyph: not a letter, digit or the punctuation words
/// start with.
fn glyph(c: char) -> bool {
    !(c.is_alphanumeric() || matches!(c, '“' | '"' | '\'' | '(' | '@' | '$' | '<' | '&'))
}

/// A control's spoken name is words: a button (or a menu item, tab or
/// radio) whose text starts with a glyph has an `aria-label`, or the glyph
/// is in an `aria-hidden` span. The desktop's law is
/// `a11y_spoken_tests.rs`; this is the web's, over the page's markup.
#[test]
fn spoken_names_have_no_glyphs() {
    let mut said = vec![];
    for (name, text) in page_files() {
        for (at, _) in text.match_indices("<button") {
            let rest = &text[at..];
            // The tag's end: a `>` that isn't an arrow function's `=>`.
            let Some(end) = rest
                .char_indices()
                .find(|&(i, c)| c == '>' && !rest[..i].ends_with('='))
                .map(|(i, _)| i)
            else {
                continue;
            };
            let tag = &rest[..end];
            if tag.contains("aria-label") || tag.contains("aria-labelledby") {
                continue;
            }
            let inner = rest[end + 1..].trim_start();
            let Some(c) = inner.chars().next() else {
                continue;
            };
            if glyph(c) {
                let line: String = inner.chars().take(30).collect();
                said.push(format!("{name}: {line}"));
            }
        }
    }
    assert!(
        said.is_empty(),
        "buttons whose spoken name starts with a glyph:\n{}",
        said.join("\n")
    );
}

/// The post's ⋯ menu: its glyph is apart from its words, which are what
/// is spoken.
#[test]
fn the_post_menus_labels_are_words() {
    let mut b = live();
    let draft = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
    b.live_items(
        &json!([{
            "id": draft, "revision": 3, "kind": "fragment", "status": "public",
            "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
            "version": 1, "contentMd": "A walk by the sea", "dirty": false,
            "stubOf": null, "forkedFrom": null, "provenance": [],
            "responses": "default", "highlight": "default"
        }])
        .to_string(),
    );
    let id = b.store.by_server(draft).unwrap().0;
    b.open(&id);
    let m = v(b.w_post_menu());
    let items = m["items"].as_array().unwrap();
    assert!(!items.is_empty());
    for i in items {
        let label = i["label"].as_str().unwrap();
        assert!(
            label.chars().next().is_some_and(char::is_alphabetic),
            "{label}"
        );
        assert!(i["icon"].as_str().is_some_and(|s| !s.is_empty()), "{i}");
    }
    assert_eq!(items[0]["label"], "Attach image or video…");
    let w = www("writing.js");
    assert!(
        w.contains(
            r#"<span class="w-ico" aria-hidden="true">${esc(i.icon)}</span>` : ''}${esc(i.label)}"#
        ),
        "the menu hides the glyph"
    );
}

// ---------------------------------------------------------------- wording

#[test]
fn the_agentic_hint_says_client_access() {
    assert!(crate::web_agentic::EXTERNAL_HINT.contains("(Blyg › Client access)"));
    assert!(!crate::web_agentic::EXTERNAL_HINT.contains("Access tokens"));
}

/// The card's hopper button says what it does.
#[test]
fn the_cards_hopper_button_is_a_verb() {
    let c = www("core.js");
    assert!(c.contains("<small>Add to hopper…</small>"), "core.js");
    assert!(!c.contains("<small>Hopper</small>"));
}

/// The hold-a-sentence menu's link copies the post's `[[id]]`, as the
/// studio's "copy [[id]]" does, and is named so.
#[test]
fn the_passage_menus_link_is_copy_id() {
    let h = www("index.html");
    assert!(!h.contains("[[ Link"), "index.html");
    assert_eq!(
        h.matches(r#"data-pm="link">Copy [[id]]</button>"#).count(),
        2
    );
}

/// Studio `settings.tsx:340,349`.
#[test]
fn the_avatar_buttons_take_the_studios_words() {
    let w = www("writing.js");
    assert!(w.contains(r#"data-x="avatar">Upload avatar</button>"#));
    assert!(w.contains(r#">Clear avatar</button>"#));
    assert!(!w.contains(r#"data-x="avatar">Upload…</button>"#));
}

/// Studio `more.tsx:186-190`: the backup is beta.
#[test]
fn the_backup_row_carries_the_studios_beta_note() {
    let h = www("hub.js");
    assert!(
        h.contains("Beta: may not work properly on large blygs due to read limits."),
        "hub.js"
    );
    assert!(h.contains("npm run backup -- --base"));
}
