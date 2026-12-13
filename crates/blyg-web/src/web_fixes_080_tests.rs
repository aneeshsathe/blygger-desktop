//! --- web 0.80 fixes --- What the 0.34.0 web user-testing pass found in
//! Reading and Stale Refs, driven as `www/*.js` drives it. Where the fault
//! was in the page's own files (a link that navigated, a toast under a
//! panel, a selection dropped), those files are read.

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";
const TIDES: &str = "01txdes0000000000000000000";
const REPLY: &str = "01repxy0000000000000000000";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

/// The www file `name`, as served.
fn www(name: &str) -> String {
    std::fs::read_to_string(format!("{}/www/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn row(sub: &str, rid: &str, kind: &str, md: &str, html: &str, stub_of: Value) -> Value {
    json!({
        "subscriptionId": sub, "remoteId": rid, "subscriptionTitle": format!("Sample {sub}"),
        "origin": format!("https://{sub}.blyg.example.com"), "kind": kind, "version": 1,
        "created": "2026-11-04T09:00:00Z", "updated": "2026-11-04T09:00:00Z",
        "observedAt": "2026-11-04T09:05:00Z", "contentMd": md, "contentHtml": html,
        "readVersion": null, "hoppers": [], "stubOf": stub_of,
    })
}

fn wire(id: &str, md: &str, kind: &str) -> Value {
    json!({
        "id": id, "revision": 3, "kind": kind, "status": "public",
        "created": "2026-11-03T09:00:00Z", "updated": "2026-11-03T09:00:00Z",
        "version": 1, "contentMd": md, "dirty": false, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    })
}

fn card(b: &Burrow, key: &str) -> Value {
    v(b.reading_view(NOW, "", false))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == key)
        .cloned()
        .unwrap_or_else(|| panic!("no card {key}"))
}

/// The value of `z-index` in the first rule whose selector is `sel`.
fn z_index(css: &str, sel: &str) -> i64 {
    let at = css
        .find(&format!("{sel}{{"))
        .or_else(|| css.find(&format!("{sel} {{")))
        .unwrap_or_else(|| panic!("no rule {sel}"));
    let rule = &css[at..at + css[at..].find('}').unwrap()];
    let z = rule
        .split("z-index")
        .nth(1)
        .unwrap_or_else(|| panic!("{sel} has no z-index"));
    z.trim_start_matches([':', ' '])
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

// ------------------------------------------------------------ B1

/// Phone, B1: the "↩ in response to" link in a reply's full view was an
/// `<a href="#">`, which the phone's hash router read as Back, so tapping
/// it left the post for the list. No part of the page links to `#`: the
/// held copy and the peek page open from buttons drawn as links.
#[test]
fn no_link_in_the_page_points_at_a_bare_hash() {
    for name in [
        "web-reading.js",
        "core.js",
        "desk.js",
        "phone.js",
        "index.html",
    ] {
        let src = www(name);
        assert!(!src.contains("href=\"#\""), "{name} links to #");
    }
    let wr = www("web-reading.js");
    // The peek variant: its handler takes the button as well as a link.
    assert!(
        wr.contains("closest('[data-wr-id]')"),
        "the peek click takes any [data-wr-id], the bar's button too"
    );
}

// ------------------------------------------------------------ I1

/// I1: a toast said under an open panel (Stale Refs, Subscriptions, the
/// settings sheet) was hidden behind it. While one is open, toasts go to
/// a layer of their own above every panel.
#[test]
fn a_toast_shows_above_every_panel() {
    let html = www("index.html");
    let over = html
        .find("id=\"toast-over\"")
        .expect("a toast above panels");
    let phone_end = html.find("id=\"p-loading\"").unwrap();
    assert!(
        over > phone_end,
        "outside the desk and the phone, whose stacking it can't leave"
    );
    let top = z_index(&www("style.css"), ".toast-over");
    for (file, sel) in [
        ("web-reading.css", ".wr-panel"),
        ("writing.css", ".w-sheet"),
        ("writing.css", ".w-at"),
    ] {
        assert!(top > z_index(&www(file), sel), "above {sel}");
    }
    assert!(
        top < z_index(&www("style.css"), ".signin"),
        "under the sign-in"
    );
    assert!(www("core.js").contains("#toast-over"), "toast() uses it");
}

// ------------------------------------------------------------ I3

/// Phone, I3: ↩ Reply in the post's toolbar ignored selected text. The
/// selection is read on pointerdown (before the press clears it), as the
/// desk does, and handed to the reply.
#[test]
fn the_phone_toolbar_reply_takes_the_selected_passage() {
    let phone = www("phone.js");
    assert!(
        phone.contains("$('#p-pacts').addEventListener('pointerdown'"),
        "the selection is read before the press clears it"
    );
    assert!(
        phone.contains("reply(readKey, passage)"),
        "and passed to the reply"
    );
}

// ------------------------------------------------------------ I4

/// I4: a heading-less one-paragraph fragment's card showed its title with
/// the raw markers (`~~struck~~`, `mc^2^`, `H~2~O`, `==marked==`). A card
/// isn't a plain destination (studio 0.80): its title is drawn as written.
#[test]
fn a_cards_title_is_drawn_as_written() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let md = "An invented note with ~~struck words~~ kept, E = mc^2^, water is H~2~O, and ==a highlight==.";
    let rows = json!([
        row("a", TIDES, "fragment", md, "", Value::Null),
        row("a", REPLY, "fragment", "Plain words only.", "", Value::Null),
    ]);
    b.live_reading(&rows.to_string(), "[]");
    let c = card(&b, &format!("a|{TIDES}"));
    let html = c["titleHtml"].as_str().expect("titleHtml");
    for want in ["<sup>2</sup>", "<sub>2</sub>", "<mark>a highlight</mark>"] {
        assert!(html.contains(want), "{want} in {html}");
    }
    assert!(
        html.contains("<s>struck words</s>") || html.contains("<del>struck words</del>"),
        "{html}"
    );
    for raw in ["~~", "^2^", "~2~", "=="] {
        assert!(!html.contains(raw), "{raw} left in {html}");
    }
    // The plain title stays plain (a label, search).
    assert!(c["title"].as_str().unwrap().contains("~~struck words~~"));
    // Nothing to draw: no HTML, the plain title is used.
    let plain = card(&b, &format!("a|{REPLY}"));
    assert_eq!(plain["titleHtml"], Value::Null);
    let core = www("core.js");
    assert!(core.contains("r.titleHtml"), "the card draws it");
}

/// The title's HTML is someone else's words: rendered here and cleaned.
#[test]
fn a_cards_drawn_title_is_sanitized() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let md = "A ~~note~~ <img src=x onerror=alert(1)> [x](javascript:alert(1))";
    b.live_reading(
        &json!([row("a", TIDES, "fragment", md, "", Value::Null)]).to_string(),
        "[]",
    );
    let c = card(&b, &format!("a|{TIDES}"));
    if let Some(html) = c["titleHtml"].as_str() {
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("href=\"javascript"), "{html}");
    }
}

// ------------------------------------------------------------ P6

/// P6: a reply's full view showed the new "↩ in response to" bar and the
/// old "↩ replies to <host> v1" chip. The bar is enough; and when what it
/// answers is your own post, it says so.
#[test]
fn a_replys_full_view_names_what_it_answers_once_and_says_your_post() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_items(
        &json!([wire(
            TIDES,
            "# Tide tables\n\nThe spring tide runs high.",
            "thread"
        )])
        .to_string(),
    );
    let target = json!({ "origin": format!("{BASE}/"), "id": TIDES, "version": 1 });
    b.live_reading(
        &json!([row(
            "b",
            REPLY,
            "fragment",
            "Agreed.",
            "<p>Agreed.</p>",
            target
        )])
        .to_string(),
        "[]",
    );
    let key = format!("b|{REPLY}");
    let irt = card(&b, &key)["irt"].clone();
    assert_eq!(
        irt["text"], "↩ in response to your post Tide tables",
        "{irt}"
    );
    assert_eq!(irt["lead"], "↩ in response to your post");
    let post = v(b.open_reading(&key, NOW));
    assert_eq!(post["irt"]["lead"], "↩ in response to your post");
    let chips: Vec<&str> = post["lineage"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    assert!(
        !chips.iter().any(|c| c.starts_with("↩ replies to")),
        "the bar says it: {chips:?}"
    );
    // Someone else's: no "your post".
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let theirs = json!({ "origin": "https://a.blyg.example.com/", "id": TIDES, "version": 1 });
    b.live_reading(
        &json!([
            row(
                "a",
                TIDES,
                "thread",
                "# Tide tables\n\nHigh.",
                "<h1>Tide tables</h1><p>High.</p>",
                Value::Null
            ),
            row("b", REPLY, "fragment", "Agreed.", "<p>Agreed.</p>", theirs),
        ])
        .to_string(),
        "[]",
    );
    assert_eq!(card(&b, &key)["irt"]["lead"], "↩ in response to");
    let wr = www("web-reading.js");
    let core = www("core.js");
    assert!(wr.contains("i.lead") && core.contains("r.irt.lead"));
}

// ------------------------------------------------------------ Stale Refs, the page

/// I5: Stale Refs' "Change" opened Settings at its top, and Save went
/// back to the hub. It opens at Housekeeping, and closing it comes back
/// to Stale Refs.
#[test]
fn change_opens_housekeeping_and_comes_back_to_stale_refs() {
    let writing = www("writing.js");
    assert!(
        writing.contains("export async function openSettings({ section"),
        "openSettings takes the section to open at"
    );
    assert!(writing.contains("section === 'housekeeping'"));
    let parity = www("parity.js");
    assert!(
        parity.contains("openSettings({ section: 'housekeeping'"),
        "Change asks for Housekeeping"
    );
    assert!(parity.contains("go('updates')"), "and comes back");
}

/// I6: a question (Notice, Withdraw, Refresh All) jumped the sheet to its
/// top and, answered, left focus on the page's body; ticking a checkbox
/// redrew and dropped focus. The place and the focus come back.
#[test]
fn stale_refs_keeps_its_place_and_focus_around_a_question() {
    let parity = www("parity.js");
    assert!(parity.contains("function srReturn("), "a way back");
    // Any redraw of the panel (a ticked box, the list read again after an
    // action) draws the focused control again focused.
    let wr = www("web-reading.js");
    assert!(
        wr.contains("if (kept) $(kept, b)?.focus("),
        "focus returns to the box ticked"
    );
}

/// P1, P9, P10: the chips in the panel's own face; a phone's tap targets
/// at least 32 px; a row's title opens its thread.
#[test]
fn stale_refs_rows_read_and_tap_well() {
    let css = www("web-reading.css");
    let chip = &css[css.find(".sr-chip {").unwrap()..];
    let chip = &chip[..chip.find('}').unwrap()];
    assert!(
        !chip.contains("var(--fui)"),
        "the theme's face is a serif on some themes: {chip}"
    );
    assert!(css.contains("/* P9 */"), "phone tap targets");
    let parity = www("parity.js");
    assert!(
        parity.contains("data-sr-open=\"${esc(t.id)}\""),
        "a row's title opens its thread"
    );
}
