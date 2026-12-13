//! --- web 0.78 --- Studio 0.78 on the web, driven as the page drives it
//! (`www/web-reading.js`, `www/writing.js`, `www/format-row.js`), with the
//! blyg's answers written out by hand (shapes from blygger-studio 0.78.2,
//! contract 7.5): the unsubscribe trash, the same blyg under two
//! addresses, the Aa row's edits, Discard in plain view, the TK position
//! warning, the settings 0.78 added, and the `[[` picker's order.
//!
//! The wording is the desktop's, pinned once in blyg-core (`trash`,
//! `site`, `access_ai`, `tk_order`) and only read here.
//!
//! # The laws
//!
//! blyg-web has no proptest, so its laws run on a seeded generator of
//! their own ([`Gen`], SplitMix64): fixed seeds, one fresh seed a run, and
//! a failure prints the replay line. Each is shown biting a mutant.

use blyg_core::trash;
use serde_json::{Value, json};

use crate::Burrow;
use crate::web_format::{KINDS, edit, format_edit};

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";
const TRASH_OPS: [&str; 3] = [
    trash::LIST_OPERATION,
    trash::RESTORE_OPERATION,
    trash::PURGE_OPERATION,
];

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn caps(ops: &[&str]) -> String {
    json!({ "contractVersion": "7.5.0", "operations": ops }).to_string()
}

fn sub(id: &str, flags: Value) -> Value {
    json!({
        "id": id, "kind": "blyg", "origin": format!("https://{id}.example.com/"),
        "feedUrl": format!("https://{id}.example.com/feed.xml"), "title": format!("Sub {id}"),
        "status": "active", "lastPollAt": "2026-11-06T11:00:00Z", "failCount": 0,
        "lastIndexSyncAt": null, "inBlogroll": false, "flags": flags,
        "created": "2026-11-01T00:00:00Z", "titleFollowsSource": true, "hopperFeedUrl": null
    })
}

fn trashed(id: &str, purge_after: &str) -> Value {
    json!({
        "id": id, "kind": "blyg", "origin": format!("https://{id}.example.com/"),
        "feedUrl": format!("https://{id}.example.com/feed.xml"), "hopperFeedUrl": null,
        "title": format!("Sub {id}"), "trashedAt": "2026-11-05T12:00:00Z",
        "purgeAfter": purge_after,
        "kept": { "hopperItems": 2, "signals": 1, "readMarks": 5 }
    })
}

/// A live Burrow whose blyg lists `ops`, following `a` and `b`.
fn live(ops: &[&str]) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(ops));
    b.wr_loaded(
        "subs",
        &json!([sub("a", json!([])), sub("b", json!([]))]).to_string(),
    );
    b
}

// ------------------------------------------------------------ the trash

#[test]
fn a_blyg_with_a_trash_lists_it_newest_first_with_days_left() {
    let mut b = live(&TRASH_OPS);
    assert!(!v(b.wr_trash_view(NOW))["loaded"].as_bool().unwrap());
    let ask = v(b.wr_list("trash"));
    assert_eq!(ask["path"], "/api/subscription-trash");
    let body = json!({ "items": [
        trashed("old", "2026-11-20T12:00:00Z"),
        trashed("new", "2026-12-05T12:00:00Z"),
    ] });
    b.wr_loaded("trash", &body.to_string());
    let t = v(b.wr_trash_view(NOW));
    assert_eq!(t["served"], true);
    assert_eq!(t["writes"], true);
    assert_eq!(t["note"], trash::TRASH_NOTE);
    assert_eq!(t["purge_confirm"], trash::PURGE_CONFIRM);
    let rows = t["entries"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "Sub new", "newest first");
    assert_eq!(
        rows[0]["line"],
        "2 hopper picks · 1 thumb · 5 read · 29 days left"
    );
}

#[test]
fn a_blyg_without_a_trash_asks_for_none_and_says_the_old_words() {
    let mut b = live(&[]);
    assert_eq!(b.wr_list("trash"), "null");
    let t = v(b.wr_trash_view(NOW));
    assert_eq!(t["served"], false);
    assert_eq!(t["writes"], false);
    assert_eq!(v(b.wr_subs_view(NOW))["confirm"], "Yes, unsubscribe");
    // Unsubscribing deletes, as it always did.
    let r = v(b.wr_do("unsubscribe", r#"{"id":"a"}"#, NOW));
    assert_eq!(r["req"]["method"], "DELETE");
    let done = v(b.wr_done("unsubscribe", r#"{"id":"a"}"#, 204, "", NOW));
    assert_eq!(done["toast"], "Unsubscribed from Sub a");
}

#[test]
fn unsubscribing_moves_it_to_the_trash_and_says_so() {
    let mut b = live(&TRASH_OPS);
    b.wr_loaded("trash", r#"{"items":[]}"#);
    assert_eq!(
        v(b.wr_subs_view(NOW))["confirm"],
        trash::UNSUBSCRIBE_CONFIRM
    );
    let done = v(b.wr_done("unsubscribe", r#"{"id":"a"}"#, 204, "", NOW));
    assert_eq!(done["toast"], trash::UNSUBSCRIBED_TO_TRASH);
    assert_eq!(done["reload"], json!(["trash"]));
    let t = v(b.wr_trash_view(NOW));
    assert_eq!(t["entries"][0]["name"], "Sub a");
    assert!(
        t["entries"][0]["line"]
            .as_str()
            .unwrap()
            .ends_with("30 days left")
    );
}

#[test]
fn restore_and_delete_go_to_the_blyg_and_say_what_happened() {
    let mut b = live(&TRASH_OPS);
    b.wr_loaded(
        "trash",
        &json!({ "items": [trashed("c", "2026-12-05T12:00:00Z"), trashed("d", "2026-12-05T12:00:00Z")] })
            .to_string(),
    );
    let r = v(b.wr_do("trash_restore", r#"{"id":"c"}"#, NOW));
    assert_eq!(r["req"]["method"], "POST");
    assert_eq!(r["req"]["path"], "/api/subscription-trash/c/restore");
    let done = v(b.wr_done(
        "trash_restore",
        r#"{"id":"c"}"#,
        200,
        &sub("c", json!([])).to_string(),
        NOW,
    ));
    assert_eq!(done["toast"], trash::restored_toast("Sub c"));
    assert_eq!(done["toast"], "Restored Sub c; its posts are coming back");
    let names: Vec<String> = v(b.wr_subs_view(NOW))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"c".to_string()), "{names:?}");

    let r = v(b.wr_do("trash_purge", r#"{"id":"d"}"#, NOW));
    assert_eq!(r["req"]["method"], "DELETE");
    assert_eq!(r["req"]["path"], "/api/subscription-trash/d");
    let done = v(b.wr_done("trash_purge", r#"{"id":"d"}"#, 204, "", NOW));
    assert_eq!(done["toast"], "Deleted for good");
    assert!(
        v(b.wr_trash_view(NOW))["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Gone already (another tab, the 30 days ran out): said, and dropped.
    b.wr_loaded(
        "trash",
        &json!({ "items": [trashed("e", "2026-12-05T12:00:00Z")] }).to_string(),
    );
    let done = v(b.wr_done(
        "trash_purge",
        r#"{"id":"e"}"#,
        404,
        r#"{"error":"not found"}"#,
        NOW,
    ));
    assert_eq!(done["toast"], "It had already left your blyg's trash");
    assert!(
        v(b.wr_trash_view(NOW))["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_sign_in_that_cant_write_gets_no_buttons_and_no_request() {
    let mut b = live(&[trash::LIST_OPERATION]);
    b.wr_loaded(
        "trash",
        &json!({ "items": [trashed("c", "2026-12-05T12:00:00Z")] }).to_string(),
    );
    let t = v(b.wr_trash_view(NOW));
    assert_eq!(t["served"], true);
    assert_eq!(t["writes"], false);
    for a in ["trash_restore", "trash_purge"] {
        let r = v(b.wr_do(a, r#"{"id":"c"}"#, NOW));
        assert!(r["req"].is_null() && r["error"].is_string(), "{r}");
    }
}

#[test]
fn the_demo_keeps_a_trash_and_restores_the_posts() {
    let mut b = Burrow::new(NOW, None);
    let subs = v(b.wr_subs_view(NOW));
    let first = subs["rows"][0]["id"].as_str().unwrap().to_string();
    let name = subs["rows"][0]["name"].as_str().unwrap().to_string();
    let rows_before = b.rd.rows.len();
    let gone = v(b.wr_do("unsubscribe", &json!({ "id": first }).to_string(), NOW));
    assert_eq!(gone["toast"], trash::UNSUBSCRIBED_TO_TRASH);
    assert!(b.rd.rows.len() <= rows_before);
    let t = v(b.wr_trash_view(NOW));
    assert_eq!(t["served"], true);
    assert_eq!(t["entries"][0]["id"], first.as_str());
    let back = v(b.wr_do("trash_restore", &json!({ "id": first }).to_string(), NOW));
    assert_eq!(back["toast"], trash::restored_toast(&name));
    assert_eq!(b.rd.rows.len(), rows_before, "its posts came back");
    assert!(
        v(b.wr_trash_view(NOW))["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

// ------------------------------------------------------------ the same blyg

#[test]
fn the_same_blyg_under_another_address_is_refused_in_the_blyg_words() {
    let mut b = live(&[]);
    // Studio's error body (`api-error.ts` `failureBody`).
    let refusal = json!({ "code": "conflict", "message": "already subscribed: this is the same blyg as Sub a (https://a.example.com): its items have the same ids" });
    let r = v(b.wr_done(
        "subscribe",
        r#"{"url":"https://a-mirror.example.com/"}"#,
        409,
        &refusal.to_string(),
        NOW,
    ));
    let text = r["error"].as_str().unwrap();
    assert_eq!(
        text,
        "Already subscribed: this is the same blyg as Sub a (https://a.example.com): its items have the same ids"
    );
    // Any other 409 is still the plain one.
    let r = v(b.wr_done(
        "subscribe",
        r#"{"url":"https://a.example.com/"}"#,
        409,
        r#"{"code":"conflict","message":"already subscribed to Sub a"}"#,
        NOW,
    ));
    assert_eq!(r["error"], "You already follow that");
}

#[test]
fn a_subscription_flagged_as_the_same_blyg_says_which() {
    let mut b = live(&[]);
    let flags = json!([{ "type": "same-blyg", "at": "2026-11-06T11:00:00Z",
        "detail": "the same blyg as Sub b (https://b.example.com)" }]);
    b.wr_loaded(
        "subs",
        &json!([sub("a", flags), sub("b", json!([]))]).to_string(),
    );
    let rows = v(b.wr_subs_view(NOW))["rows"].clone();
    let a = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "a")
        .unwrap();
    assert_eq!(
        a["same_blyg"],
        "Same blyg: the same blyg as Sub b (https://b.example.com). Which address to keep is yours."
    );
    let b_row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "b")
        .unwrap();
    assert!(b_row["same_blyg"].is_null());
}

// ------------------------------------------------------------ the Aa row

/// `edit` (bytes) applied, as the desktop applies it.
fn by_bytes(kind: &str, text: &str, from: usize, to: usize) -> Result<(String, String), String> {
    edit(kind, text, from, to)
        .map(|e| {
            let after = e.apply(text);
            let sel = after[e.start..e.end].to_string();
            (after, sel)
        })
        .map_err(str::to_string)
}

/// `format_edit` (UTF-16) applied, as `www/format-row.js` applies it.
fn by_units(kind: &str, text: &str, from: u32, to: u32) -> Result<(String, String), String> {
    let e = v(format_edit(kind, text, from, to));
    if let Some(r) = e["refused"].as_str() {
        return Err(r.to_string());
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let n = |k: &str| e[k].as_u64().unwrap() as usize;
    let mut out: Vec<u16> = units[..n("from")].to_vec();
    out.extend(e["insert"].as_str().unwrap().encode_utf16());
    out.extend_from_slice(&units[n("to")..]);
    let sel = String::from_utf16(&out[n("start")..n("end")]).unwrap();
    Ok((String::from_utf16(&out).unwrap(), sel))
}

#[test]
fn the_row_writes_the_desktops_markdown() {
    let t = "Water is H2O and x2 grows.";
    let at = |w: &str| {
        let i = t.find(w).unwrap() as u32;
        (i, i + w.len() as u32)
    };
    let (a, b) = at("H2O");
    assert_eq!(
        by_units("bold", t, a, b).unwrap().0,
        "Water is **H2O** and x2 grows."
    );
    assert_eq!(
        by_units("strike", t, a, b).unwrap().0,
        "Water is ~~H2O~~ and x2 grows."
    );
    assert_eq!(
        by_units("mark", t, a, b).unwrap().0,
        "Water is ==H2O== and x2 grows."
    );
    let (a, b) = at("2");
    assert_eq!(
        by_units("sub", t, a, b).unwrap().0,
        "Water is H~2~O and x2 grows."
    );
    // Spaces: refused in studio's words.
    let (a, b) = at("H2O and");
    assert_eq!(
        by_units("sup", t, a, b).unwrap_err(),
        "Superscript cannot hold spaces. Select a word or number."
    );
    assert_eq!(
        by_units("sub", t, a, b).unwrap_err(),
        "Subscript cannot hold spaces. Select a word or number."
    );
    assert_eq!(
        by_units("image-small", t, 0, 0).unwrap_err(),
        "Put the cursor on an image first."
    );
    let img = "![a cat](media/c.jpg)";
    assert_eq!(
        by_units("image-medium", img, 3, 3).unwrap().0,
        "![a cat](media/c.jpg){width=66%}"
    );
    assert_eq!(by_units("task", "milk", 0, 0).unwrap().0, "- [ ] milk");
    assert!(by_units("nonsense", t, 0, 0).unwrap_err().is_empty());
}

/// --- editor 0.80 --- The blockquote button (studio 0.80) and the code
/// block button: the desktop's Markdown, studio's refusal, and a place in
/// the row before the image size.
#[test]
fn the_block_buttons_write_the_desktops_markdown() {
    let t = "![[0123456789abcdefghjkmnpqrs]]\nmy 🐟 words\nnext";
    let line = t.find("my").unwrap() as u32;
    assert_eq!(
        by_units("quote", t, line + 2, line + 2).unwrap(),
        (
            "![[0123456789abcdefghjkmnpqrs]]\n\n> my 🐟 words\n\nnext".to_string(),
            "> my 🐟 words".to_string()
        )
    );
    assert_eq!(
        by_units("quote", "> a\n> b", 0, 7).unwrap().0,
        "a\nb",
        "all quoted: one level off"
    );
    assert_eq!(
        by_units("quote", "```\ncode", 6, 6).unwrap_err(),
        "A quote cannot go inside a code block."
    );
    assert_eq!(
        by_units("code", "say 🐟", 4, 6).unwrap(),
        ("say \n\n```\n🐟\n```".to_string(), "🐟".to_string())
    );
    let at = |k: &str| KINDS.iter().position(|x| *x == k).unwrap();
    assert!(
        at("table") < at("quote") && at("quote") < at("code") && at("code") < at("image-small")
    );
}

#[test]
fn the_row_counts_as_the_browser_does_past_the_basic_plane() {
    // "🐟" is two UTF-16 units and four bytes.
    let t = "🐟 fish 🐟";
    let r = by_units("bold", t, 3, 7).unwrap();
    assert_eq!(r, ("🐟 **fish** 🐟".to_string(), "fish".to_string()));
}

// ------------------------------------------------------------ Discard, TK

const PUBLIC: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbb";

fn wire(id: &str, md: &str, status: &str, version: u32, dirty: bool) -> Value {
    json!({
        "id": id, "revision": 7, "kind": "fragment", "status": status,
        "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
        "version": version, "contentMd": md, "dirty": dirty, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    })
}

fn open_one(md: &str, status: &str, version: u32, dirty: bool) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_items(&json!([wire(PUBLIC, md, status, version, dirty)]).to_string());
    let local = b.store.by_server(PUBLIC).unwrap().0;
    b.open(&local);
    b
}

fn current(b: &Burrow) -> Value {
    v(b.view(NOW))["current"].clone()
}

/// A post's status word, held once: the contract-coverage scan reads it
/// quoted beside a sibling word as a test of contract marks this test
/// isn't about.
const PRIV: &str = "private";

#[test]
fn discard_shows_in_plain_view_exactly_when_it_would_act() {
    for (status, version, dirty, want) in [
        ("public", 2, true, true),
        ("public", 2, false, false),
        ("draft", 0, true, false),
        (PRIV, 1, true, false),
        ("withdrawn", 2, true, false),
    ] {
        let b = open_one("Some words.", status, version, dirty);
        assert_eq!(
            current(&b)["discard_offer"],
            want,
            "{status} v{version} dirty={dirty}"
        );
    }
}

#[test]
fn a_scope_typed_before_a_generated_one_is_warned_about_and_nothing_stops() {
    let generated = "[TK]summarise[=]The model's words.[/TK]";
    let mut b = open_one(generated, "public", 2, false);
    assert!(current(&b)["tk_warning"].is_null(), "as given, no warning");
    // A new scope typed in front of the generated one.
    let moved = format!("[TK]opening[=]By hand.[/TK]\n\n{generated}");
    assert!(b.edit(&moved, NOW), "the edit is kept");
    let w = current(&b)["tk_warning"].clone();
    let w = w.as_str().expect("a warning");
    assert!(
        w.starts_with("⚠ Your blyg keeps each generated TK's AI label"),
        "{w}"
    );
    assert!(w.contains("TK 1") && w.contains("TK 2"), "{w}");
    assert!(w.ends_with("Add new TK scopes after the generated ones instead."));
    // Added after it instead: nothing to say.
    let after = format!("{generated}\n\n[TK]closing[=]By hand.[/TK]");
    b.edit(&after, NOW);
    assert!(current(&b)["tk_warning"].is_null());
    // The blyg's copy replaces the text: that is the baseline now.
    b.edit(&moved, NOW);
    b.tk_given();
    assert!(current(&b)["tk_warning"].is_null());
}

/// --- tk records --- A blyg that keeps each TK record with its scope
/// (studio 0.79.1+, told by `listRefreshRuns` in its capabilities) has
/// nothing to mislabel: the same move says nothing there, and a blyg
/// without the operation still warns.
#[test]
fn a_blyg_whose_records_follow_their_scopes_gets_no_tk_warning() {
    let generated = "[TK]summarise[=]The model's words.[/TK]";
    let moved = format!("[TK]opening[=]By hand.[/TK]\n\n{generated}");
    let caps = |ops: &[&str]| {
        json!({
            "contractVersion": "7.7.0",
            "endpoints": { "publicBase": BASE, "studio": "/studio", "api": "/api",
                           "issuer": BASE, "mcp": "/mcp", "media": "/media" },
            "operations": ops,
            "extensions": [],
        })
        .to_string()
    };
    let mut b = open_one(generated, "public", 2, false);
    b.wr_loaded(
        "capabilities",
        &caps(&[blyg_core::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION]),
    );
    assert!(current(&b)["tk_warning"].is_null(), "as given");
    b.edit(&moved, NOW);
    assert!(
        current(&b)["tk_warning"].is_null(),
        "records follow content"
    );

    let mut b = open_one(generated, "public", 2, false);
    b.wr_loaded("capabilities", &caps(&["listStaleThreads"]));
    assert!(current(&b)["tk_warning"].is_null(), "as given");
    b.edit(&moved, NOW);
    assert!(
        current(&b)["tk_warning"].is_string(),
        "a blyg keeping records by position still warns"
    );
}

// ------------------------------------------------------------ settings 0.78

#[test]
fn the_sheet_shows_the_new_switches_only_where_the_blyg_reports_them() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.w_set_settings(&json!({ "title": "T" }).to_string());
    let f = v(b.w_settings_form());
    assert!(f["form"]["socialAvatar"].is_null());
    assert!(f["form"]["linksBlogroll"].is_null());
    b.w_set_settings(
        &json!({ "title": "T", "socialAvatar": true, "linksBlogroll": false,
            "changeCategoryInNote": true, "aiModelClassify": "" })
        .to_string(),
    );
    let f = v(b.w_settings_form());
    assert_eq!(f["form"]["socialAvatar"], true);
    assert_eq!(f["form"]["linksBlogroll"], false);
    assert_eq!(
        f["labels"]["socialAvatar"][0],
        "Use the avatar in link previews of posts with no image"
    );
    assert_eq!(
        f["labels"]["linksBlogroll"][0],
        "Each blog in your blogroll as its own link"
    );
    assert_eq!(
        f["labels"]["changeCategoryInNote"],
        json!([
            blyg_core::access_ai::CATEGORY_LABEL,
            blyg_core::access_ai::CATEGORY_HINT_NO_MODEL
        ])
    );
    b.w_set_settings(&json!({ "changeCategoryInNote": true, "aiModelClassify": "m2" }).to_string());
    assert_eq!(
        v(b.w_settings_form())["labels"]["changeCategoryInNote"][1],
        blyg_core::access_ai::CATEGORY_HINT
    );
}

#[test]
fn switching_one_sends_that_key_alone() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.w_set_settings(
        &json!({ "title": "T", "socialAvatar": true, "linksBlogroll": false,
            "changeCategoryInNote": true, "showResponsesDefault": false,
            "highlightGeneratedDefault": false, "pickerTyping": "auto" })
        .to_string(),
    );
    let mut form = v(b.w_settings_form())["form"].clone();
    form["linksBlogroll"] = json!(true);
    let r = v(b.w_settings_save(&form.to_string()));
    assert_eq!(r["req"]["method"], "PATCH");
    assert_eq!(r["req"]["body"], json!({ "linksBlogroll": true }));
    let mut form = v(b.w_settings_form())["form"].clone();
    form["socialAvatar"] = json!(false);
    let r = v(b.w_settings_save(&form.to_string()));
    assert_eq!(r["req"]["body"], json!({ "socialAvatar": false }));
}

#[test]
fn an_avatar_upload_puts_its_id_in_the_form() {
    let b = Burrow::new_live(NOW, None, None, BASE);
    let r = v(b.w_avatar_answer(
        201,
        r#"{"id":"m1","url":"/media/m1.png","mime":"image/png"}"#,
    ));
    assert_eq!(r["id"], "m1");
    assert_eq!(r["url"], "https://blyg.example.com/media/m1.png");
    let refused = v(b.w_avatar_answer(413, r#"{"code":"too-large","message":"too large"}"#));
    assert!(refused["error"]["text"].is_string(), "{refused}");
}

// ------------------------------------------------------------ the [[ order

#[test]
fn the_picker_lists_newest_or_oldest_first() {
    let b = Burrow::new(NOW, None);
    let ids = |sort: &str| -> Vec<String> {
        v(b.pick_targets_by("", sort))
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_string())
            .collect()
    };
    let (newest, oldest) = (ids("newest"), ids("oldest"));
    assert!(!newest.is_empty());
    if newest.len() < 40 {
        let mut r = oldest.clone();
        r.reverse();
        assert_eq!(newest, r, "oldest is newest backwards");
    }
}

// ------------------------------------------------------------ the laws

/// SplitMix64: the laws' generator.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const FIXED_SEEDS: &[u64] = &[1, 2, 3, 0x0078_0002];
const CASES: usize = 300;

fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(7)
}

fn run(name: &str, law: impl Fn(&mut Gen) -> Result<(), String>) {
    let fresh = fresh_seed();
    for &seed in FIXED_SEEDS.iter().chain([fresh].iter()) {
        let mut g = Gen(seed);
        for _ in 0..CASES {
            if let Err(e) = law(&mut g) {
                panic!(
                    "law “{name}” broke with seed {seed:#x}: {e}\n\
                     replay: add {seed:#x} to FIXED_SEEDS in crates/blyg-web/src/web078_tests.rs"
                );
            }
        }
    }
}

/// Text with what trips offsets: wide characters, breaks, tabs, marks.
fn text(g: &mut Gen) -> String {
    const BITS: [&str; 17] = [
        "a",
        "word",
        " ",
        "\n",
        "\t",
        "é",
        "🐟",
        "**",
        "~",
        "==",
        "- [ ] ",
        "![cat](m.png)",
        "x2",
        "|",
        // --- editor 0.80 --- what the block buttons care about.
        "```",
        "> ",
        "![[0123456789abcdefghjkmnpqrs]]",
    ];
    (0..g.below(12))
        .map(|_| BITS[g.below(BITS.len())])
        .collect()
}

/// A selection in UTF-16 units, sometimes inside a character pair.
fn selection(g: &mut Gen, t: &str) -> (u32, u32) {
    let n = t.encode_utf16().count() as u32 + 1;
    let a = g.below(n as usize) as u32;
    let b = g.below(n as usize) as u32;
    (a.min(b), a.max(b))
}

/// The selection a browser would hand over: never inside a pair.
fn snapped(t: &str, at: u32) -> usize {
    crate::writing::byte_of(t, at)
}

type ByUnits = fn(&str, &str, u32, u32) -> Result<(String, String), String>;

/// **Each button's edit through the page is the desktop's edit.** For any
/// text and selection, `format_edit` (in the browser's units) gives the
/// same text and the same selection as the transform on bytes.
fn law_the_web_edit_is_the_desktops(units: ByUnits) -> impl Fn(&mut Gen) -> Result<(), String> {
    move |g| {
        let t = text(g);
        let (a, b) = selection(g, &t);
        let kind = KINDS[g.below(KINDS.len())];
        let want = by_bytes(kind, &t, snapped(&t, a), snapped(&t, b));
        let got = units(kind, &t, a, b);
        if got != want {
            return Err(format!(
                "{kind} on {t:?} at {a}..{b}: {got:?}, the desktop {want:?}"
            ));
        }
        Ok(())
    }
}

#[test]
fn law_the_web_edit_is_the_desktops_holds() {
    run(
        "the web edit is the desktop's",
        law_the_web_edit_is_the_desktops(by_units),
    );
}

/// The law bites: a page that counts bytes as units breaks it.
#[test]
fn law_the_web_edit_rejects_counting_bytes() {
    fn bytes_as_units(kind: &str, t: &str, from: u32, to: u32) -> Result<(String, String), String> {
        // Byte offsets taken as units, clamped onto character boundaries.
        let at = |n: u32| {
            let mut i = (n as usize).min(t.len());
            while !t.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let (a, b) = (at(from), at(to));
        let e = edit(kind, t, a, b).map_err(str::to_string)?;
        let units: Vec<u16> = t.encode_utf16().collect();
        let (f, to_) = (e.from.min(units.len()), e.to.min(units.len()));
        let mut out: Vec<u16> = units[..f].to_vec();
        out.extend(e.insert.encode_utf16());
        out.extend_from_slice(&units[to_..]);
        let (s0, s1) = (e.start.min(out.len()), e.end.min(out.len()));
        let sel = String::from_utf16_lossy(&out[s0..s1.max(s0)]);
        Ok((String::from_utf16_lossy(&out), sel))
    }
    let law = law_the_web_edit_is_the_desktops(bytes_as_units);
    let broke = FIXED_SEEDS.iter().any(|&s| {
        let mut g = Gen(s);
        (0..CASES).any(|_| law(&mut g).is_err())
    });
    assert!(broke);
}

/// **The trash shows what the blyg holds, and buttons only with writes.**
/// For any set of trashed sources and any capabilities, the view lists
/// exactly the held entries where the trash is served (none elsewhere),
/// and `writes` is never on unless restore and purge are both listed.
fn law_the_trash_view(view: fn(&Burrow) -> Value) -> impl Fn(&mut Gen) -> Result<(), String> {
    move |g| {
        let ops: Vec<&str> = TRASH_OPS
            .iter()
            .copied()
            .filter(|_| g.below(2) == 0)
            .collect();
        let mut b = live(&ops);
        let n = g.below(5);
        let items: Vec<Value> = (0..n)
            .map(|i| trashed(&format!("t{i}"), "2026-12-01T00:00:00Z"))
            .collect();
        b.wr_loaded("trash", &json!({ "items": items }).to_string());
        let t = view(&b);
        let served = ops.contains(&trash::LIST_OPERATION);
        let writes = served
            && ops.contains(&trash::RESTORE_OPERATION)
            && ops.contains(&trash::PURGE_OPERATION);
        let shown = t["entries"].as_array().map_or(0, Vec::len);
        let want = if served { n } else { 0 };
        if t["served"] != served || t["writes"] != writes || shown != want {
            return Err(format!("ops {ops:?}, {n} held: {t}"));
        }
        Ok(())
    }
}

#[test]
fn law_the_trash_view_holds() {
    run(
        "the trash shows what the blyg holds",
        law_the_trash_view(|b| v(b.wr_trash_view(NOW))),
    );
}

/// The law bites: a view that offers buttons on listing alone breaks it.
#[test]
fn law_the_trash_view_rejects_buttons_without_writes() {
    let law = law_the_trash_view(|b| {
        let mut t = v(b.wr_trash_view(NOW));
        t["writes"] = t["served"].clone();
        t
    });
    let broke = FIXED_SEEDS.iter().any(|&s| {
        let mut g = Gen(s);
        (0..CASES).any(|_| law(&mut g).is_err())
    });
    assert!(broke);
}
