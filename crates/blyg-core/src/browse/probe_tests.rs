//! --- browse --- The probe's reader of a page's `<link>` tags, against
//! pages written as a minifier writes them: Hugo's drops the quotes a value
//! doesn't need, so `<link rel=alternate type=application/json href=…>` is
//! what a probed page often carries (blygger-studio#181). Protocol 0.4
//! §15.4 step 1 locates the element by HTML's own attribute rules, which
//! take a value double-quoted, single-quoted or unquoted.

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
