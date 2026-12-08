//! --- browse --- Which links name a blyg item, and the reader of a page's
//! `<link>` tags that answers it. The pages here are written the way a
//! minifier writes them as well as by hand: Hugo's drops the quotes a value
//! doesn't need, so a minified page's item link is
//! `<link rel=alternate type=application/json href=…>` (blygger-studio#181),
//! and protocol 0.4 §15.4 step 1 locates the element by HTML's own
//! attribute rules — a value double-quoted, single-quoted or unquoted.

use serde_json::json;

use super::*;

#[test]
fn a_minified_page_still_names_its_item_document() {
    // `rel`, `type` and `href` are all unquoted here; an unquoted value
    // ends at whitespace or `>`.
    let html = concat!(
        "<html><head><meta charset=utf-8>",
        "<link rel=stylesheet href=/s.css>",
        "<link rel=alternate type=application/json href=/items/abc.json?x=1&amp;y=2>",
        "<link rel=alternate type=application/json href=/other.json>",
        "</head>"
    );
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/f/abc/").as_deref(),
        Some("https://blyg.example.com/items/abc.json?x=1&y=2")
    );
    // The shape the bug was reported as: the whole URL, bare.
    let html =
        "<link rel=alternate type=application/json href=https://blyg.example.com/items/abc.json>";
    assert_eq!(
        alternate_json_href(html, "https://elsewhere.example.org/p/").as_deref(),
        Some("https://blyg.example.com/items/abc.json")
    );
    // An unquoted value stops at the next attribute, not at the tag's end.
    let html = "<link href=/a.json rel=alternate type=application/json>";
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/f/abc/").as_deref(),
        Some("https://blyg.example.com/a.json")
    );
    // `data-href` is not `href`: the name stands on its own.
    let html = "<link rel=alternate type=application/json data-href=/evil.json>";
    assert_eq!(alternate_json_href(html, "https://blyg.example.com/"), None);
    let html = "<link rel=alternate type=application/json data-href=/evil.json href=/real.json>";
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/").as_deref(),
        Some("https://blyg.example.com/real.json")
    );
}

#[test]
fn an_attribute_value_in_any_of_htmls_three_forms() {
    let v = |tag: &str, name: &str| attr(tag, name).map(str::to_string);
    assert_eq!(
        v(r#"<link href="/a.json">"#, "href").as_deref(),
        Some("/a.json")
    );
    assert_eq!(
        v("<link href='/a.json'>", "href").as_deref(),
        Some("/a.json")
    );
    assert_eq!(v("<link href=/a.json>", "href").as_deref(), Some("/a.json"));
    assert_eq!(
        v("<link HREF = /a.json >", "href").as_deref(),
        Some("/a.json")
    );
    // An empty value, and a tag the page's byte ceiling left without its
    // `>`: neither is a value worth having, and neither is a panic.
    assert_eq!(v(r#"<link href="">"#, "href").as_deref(), Some(""));
    assert_eq!(v("<link href=>", "href").as_deref(), Some(""));
    assert_eq!(v("<link href=", "href").as_deref(), Some(""));
    assert_eq!(v("<link href=/a.json", "href").as_deref(), Some("/a.json"));
    // A name that only looks like one, and a tag without the attribute.
    assert_eq!(v("<link hreflang=en>", "href"), None);
    assert_eq!(v("<link data-href=/evil.json>", "href"), None);
    assert_eq!(v("<link rel=alternate>", "href"), None);
}

#[test]
fn only_the_pages_first_bytes_are_read() {
    // A `<link>` that straddles the `PAGE_BYTES` cut is not half-read.
    let tag = "<link rel=alternate type=application/json href=/items/abc.json>";
    let pad = PAGE_BYTES as usize - (tag.len() - 1);
    let html = format!("{}{tag}", "x".repeat(pad));
    assert_eq!(
        alternate_json_href(&html, "https://blyg.example.com/"),
        None
    );
    // One byte earlier it fits, and is found.
    let html = format!("{}{tag}", "x".repeat(pad - 1));
    assert_eq!(
        alternate_json_href(&html, "https://blyg.example.com/").as_deref(),
        Some("https://blyg.example.com/items/abc.json")
    );
}

#[test]
fn an_oembed_alternate_is_not_the_item_document() {
    // §15.4 step 1 compares `type` as a media type with its parameters set
    // aside: `application/json+oembed` is not `application/json`. A page
    // built by a CMS with oEmbed autodiscovery lists that link first, and
    // the first matching `<link>` is the one read, so taking it fetches a
    // document that is not an item and caches the link as naming none for
    // a week. The studio pins this page shape too.
    let html = concat!(
        "<html><head>",
        r#"<link rel="alternate" title="oEmbed (JSON)" type="application/json+oembed""#,
        r#" href="https://site.example.org/wp-json/oembed/1.0/embed?url=x" />"#,
        r#"<link rel="blyg" href="https://blyg.example.com/" />"#,
        r#"<link rel="alternate" type="application/json" href="https://blyg.example.com/items/abc.json" />"#,
        "</head></html>"
    );
    assert_eq!(
        alternate_json_href(html, "https://site.example.org/archives/a-poem.html").as_deref(),
        Some("https://blyg.example.com/items/abc.json")
    );
    // A parameter is still set aside, quoted or not.
    let html = r#"<link rel="alternate" type="application/json; charset=utf-8" href="/d.json">"#;
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/p/").as_deref(),
        Some("https://blyg.example.com/d.json")
    );
    let html = "<link rel=alternate type=application/json;charset=utf-8 href=/d.json>";
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/p/").as_deref(),
        Some("https://blyg.example.com/d.json")
    );
    // A media type that merely starts with it is another type.
    let html = "<link rel=alternate type=application/json-seq href=/no.json>";
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/p/"),
        None
    );
}

#[test]
fn finds_the_alternate_item_document() {
    let html = r#"<html><head>
        <link rel="stylesheet" href="/s.css">
        <LINK type="application/json; charset=utf-8" REL='Alternate Index' href="../items/abc.json?x=1&amp;y=2">
        <link rel="alternate" type="application/json" href="/other.json">
        </head>"#;
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/b/f/abc/").as_deref(),
        Some("https://blyg.example.com/b/f/items/abc.json?x=1&y=2")
    );
    // An RSS alternate, a `<linkx>` and an empty href don't count.
    let html = r#"<link rel="alternate" type="application/rss+xml" href="/feed.xml">
        <linkx rel="alternate" type="application/json" href="/no.json">
        <link rel="alternate" type="application/json" href="">"#;
    assert_eq!(alternate_json_href(html, "https://blyg.example.com/"), None);
    assert_eq!(alternate_json_href("", "https://blyg.example.com/"), None);
}

#[test]
fn only_a_blyg_document_from_its_own_origin_names_an_item() {
    let doc = json!({"blyg": "0.4", "id": "abc", "origin": "https://blyg.example.com/b"});
    let got = item_of_doc(&doc, "https://blyg.example.com/b/items/abc.json").unwrap();
    assert_eq!(got.origin, "https://blyg.example.com/b/");
    assert_eq!(got.id, "abc");
    // Served from elsewhere than it claims (§12.2).
    assert_eq!(
        item_of_doc(&doc, "https://evil.example.org/items/abc.json"),
        None
    );
    // Not a blyg document, or no usable id.
    let plain = json!({"id": "abc", "origin": "https://blyg.example.com/"});
    assert_eq!(item_of_doc(&plain, "https://blyg.example.com/x.json"), None);
    let bad = json!({"blyg": "0.4", "id": "a/b", "origin": "https://blyg.example.com/"});
    assert_eq!(item_of_doc(&bad, "https://blyg.example.com/x.json"), None);
}

#[test]
fn own_permalinks_need_no_request() {
    let own = vec!["https://blyg.example.com/b/".to_string()];
    let hit = |u: &str| own_permalink(u, &own).map(|r| r.id);
    assert_eq!(
        hit("https://blyg.example.com/b/f/abc/").as_deref(),
        Some("abc")
    );
    assert_eq!(
        hit("https://blyg.example.com/b/t/xyz").as_deref(),
        Some("xyz")
    );
    assert_eq!(hit("https://blyg.example.com/b/f/abc/v2/"), None);
    assert_eq!(hit("https://blyg.example.com/f/abc/"), None);
    assert_eq!(hit("https://blyg.example.com/b/about/"), None);
}

#[test]
fn a_local_classification_keeps_order_and_uses_the_cache() {
    let store = Store::open_in_memory().unwrap();
    let own = vec!["https://blyg.example.com/".to_string()];
    let hit = ItemRef {
        origin: "https://other.example.org/".into(),
        id: "q1".into(),
    };
    store
        .put_link_probe("https://other.example.org/f/q1/", Some(&hit), 1_000)
        .unwrap();
    store
        .put_link_probe("https://example.org/wiki", None, 1_000)
        .unwrap();
    let urls: Vec<String> = [
        "mailto:someone@example.org",
        "https://example.org/wiki#Section",
        "https://blyg.example.com/f/mine/",
        "https://other.example.org/f/q1/",
    ]
    .map(String::from)
    .to_vec();
    // Nothing here needs the network: everything is known or not a page.
    let got = classify(&store, &client(), &own, &urls, 2_000);
    assert_eq!(got.len(), 4);
    assert_eq!(got[0].target, None);
    assert_eq!(got[1].url, "https://example.org/wiki#Section");
    assert_eq!(got[1].target, None);
    assert_eq!(got[2].target.as_ref().map(|t| t.id.as_str()), Some("mine"));
    assert_eq!(got[3].target, Some(hit));
}

/// Protocol 0.4 §15.4 step 1 since the twenty-sixth revision (decision #124,
/// blygger-spec#48): the locating rules are a floor a receiver meets without
/// an HTML parser. Attributes are read in order, so text inside one
/// attribute's quoted value is never another attribute.
#[test]
fn attributes_are_read_in_order_and_a_quoted_value_hides_its_text() {
    let v = |tag: &str, name: &str| attr(tag, name).map(str::to_string);
    // A value planted inside another attribute's quotes is not read.
    assert_eq!(
        v(
            r#"<link title="see href=/evil.json" href=/real.json>"#,
            "href"
        )
        .as_deref(),
        Some("/real.json")
    );
    assert_eq!(
        v(
            "<link title='a href=\"/evil.json\"' href=\"/real.json\">",
            "href"
        )
        .as_deref(),
        Some("/real.json")
    );
    assert_eq!(v(r#"<link title=" href=/evil.json">"#, "href"), None);
    assert_eq!(
        v(r#"<link title="x rel=alternate" rel=stylesheet>"#, "rel").as_deref(),
        Some("stylesheet")
    );
    // A name may follow a quoted value with no space between: read in
    // order, it is still the next attribute.
    assert_eq!(
        v(r#"<link title="x"href=/a.json>"#, "href").as_deref(),
        Some("/a.json")
    );
    // A name with no value, and a value-less name before the one asked for.
    assert_eq!(
        v("<link async href=/a.json>", "href").as_deref(),
        Some("/a.json")
    );
    assert_eq!(v("<link href>", "href").as_deref(), Some(""));
    // A whole page with the planted case: the real item document wins.
    let html = concat!(
        r#"<link rel="alternate" type="application/json" "#,
        r#"title="mirror href=https://evil.example.net/x.json" href="/items/abc.json">"#
    );
    assert_eq!(
        alternate_json_href(html, "https://blyg.example.com/f/abc/").as_deref(),
        Some("https://blyg.example.com/items/abc.json")
    );
}

/// §15.4 step 1: in `href`, `&amp;` and numeric character references are
/// decoded. A WordPress page writes its ampersands as `&#038;`.
#[test]
fn numeric_character_references_in_href_are_decoded() {
    let href = |h: &str| {
        let html = format!(r#"<link rel="alternate" type="application/json" href="{h}">"#);
        alternate_json_href(&html, "https://blyg.example.com/")
    };
    let want = Some("https://blyg.example.com/items/abc.json?x=1&y=2".to_string());
    assert_eq!(href("/items/abc.json?x=1&amp;y=2"), want);
    assert_eq!(href("/items/abc.json?x=1&#038;y=2"), want);
    assert_eq!(href("/items/abc.json?x=1&#38;y=2"), want);
    assert_eq!(href("/items/abc.json?x=1&#x26;y=2"), want);
    assert_eq!(href("/items/abc.json?x=1&#X26;y=2"), want);
    // Any numeric reference, not only the ampersand's.
    assert_eq!(
        href("&#47;items&#x2F;abc.json").as_deref(),
        Some("https://blyg.example.com/items/abc.json")
    );
    // Decoded once: `&amp;#38;` is the text `&#38;`, so the URL keeps a
    // `#` (a fragment), not a second ampersand.
    assert_eq!(
        href("/a.json?q=&amp;#38;").as_deref(),
        Some("https://blyg.example.com/a.json?q=&#38;")
    );
}

/// The rest of the floor's cases (`v0.4-plan.md` §33.3), so a change to the
/// reader keeps them: names and `rel` tokens in any case, a token list, a
/// `type` parameter, and the first qualifying link in document order.
#[test]
fn the_floors_other_cases() {
    let find = |html: &str| alternate_json_href(html, "https://blyg.example.com/");
    let want = Some("https://blyg.example.com/items/abc.json".to_string());
    assert_eq!(
        find(r#"<LINK REL="Alternate" TYPE="Application/JSON" HREF="/items/abc.json">"#),
        want
    );
    assert_eq!(
        find(r#"<link rel="alternate nofollow" type="application/json" href="/items/abc.json">"#),
        want
    );
    // Two `application/json` alternates (WordPress adds its REST link): the
    // first in document order.
    let html = concat!(
        r#"<link rel="alternate" type="application/json" href="/items/abc.json">"#,
        r#"<link rel="alternate" type="application/json" href="/wp-json/wp/v2/posts/7">"#
    );
    assert_eq!(find(html), want);
}
