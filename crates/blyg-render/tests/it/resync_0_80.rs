//! The studio 0.80 render re-sync (docs/RENDER.md, "Studio 0.80.0").
//!
//! Between v0.78.2 and v0.80.0 the studio moved to markdown-it 15 and
//! linkify-it 6 (with `fuzzyLink` and `urlAuth` turned back on), and
//! `excerptFromHtml` began to leave quoted blocks out and to keep struck,
//! raised and lowered text and images visible. The parity fixtures hold
//! every case; these name each rule in one place, so a failure reads as the
//! rule it breaks.

use blyg_render::{ItemKind, anchor_label, excerpt_from_html, link_label, render_markdown};

fn p(html: &str) -> String {
    format!("<p>{html}</p>\n")
}

const QUOTE_OPEN: &str = "<blockquote class=\"blyg-transclusion\" data-blyg-id=\"01j9zq3k4m5n6p7q8r9s0t1v2w\" data-blyg-version=\"3\">";

#[test]
fn an_excerpt_keeps_formatting_that_carries_meaning() {
    // markdown.ts `markPlain` (0.80.0): ~~struck~~, ^raised^, ~lowered~,
    // and an image as [image: alt]; emphasis is dropped.
    let html = "<p><s>Gone</s> 10<sup>6</sup> H<sub>2</sub>O <del>old</del> <em>so</em> \
                <img src=\"https://images.example.org/k.png\" alt=\"a kite\"></p>\n";
    assert_eq!(
        excerpt_from_html(html, 60),
        "~~Gone~~ 10^6^ H~2~O ~~old~~ so [image: a kite]"
    );
    // An image with no alt is [image]; a mark around nothing visible is
    // dropped, its content kept.
    let html = "<p><s><img src=\"https://images.example.org/k.png\" alt=\"kite\"></s> <sup> </sup>x\
                <img src=\"https://images.example.org/n.png\"></p>\n";
    assert_eq!(excerpt_from_html(html, 60), "[image: kite] x [image]");
}

#[test]
fn an_excerpt_leaves_quoted_blocks_out() {
    let html = format!(
        "<p>Before.</p>\n{QUOTE_OPEN}\n<p>Quoted.</p>\n<blockquote>\n<p>inner</p>\n</blockquote>\n\
         <p>still quoted</p>\n</blockquote>\n<p>After.</p>\n"
    );
    assert_eq!(excerpt_from_html(&html, 60), "Before. After.");
    assert_eq!(anchor_label(&html).as_deref(), Some("“Before. After.”"));
}

#[test]
fn a_post_that_is_only_a_quote_keeps_it() {
    let html = format!("{QUOTE_OPEN}\n<p>Only the <s>quoted</s> words.</p>\n</blockquote>\n");
    assert_eq!(
        link_label(&html, ItemKind::Thread),
        "“Only the ~~quoted~~ words.”"
    );
}

#[test]
fn a_heading_label_keeps_its_superscript() {
    let html = "<h1>E = mc<sup>2</sup>, <s>not</s> <em>this</em></h1>\n<p>Body.</p>\n";
    assert_eq!(
        link_label(html, ItemKind::Fragment),
        "E = mc^2^, ~~not~~ this"
    );
}

#[test]
fn linkify_6_quoted_mail_names_are_not_links() {
    // linkify-it 6's mail name: RFC 5322 atoms, no `"`.
    assert_eq!(
        render_markdown("\"quoted\"@example.com and o'reilly@example.com"),
        p("&quot;quoted&quot;@example.com and \
           <a href=\"mailto:o'reilly@example.com\">o'reilly@example.com</a>")
    );
}

#[test]
fn linkify_6_unicode_punctuation_ends_a_link() {
    assert_eq!(
        render_markdown("見てhttps://example.com/パス、次"),
        p(
            "見て<a href=\"https://example.com/%E3%83%91%E3%82%B9\">https://example.com/パス</a>、次"
        )
    );
}

#[test]
fn linkify_6_ipv6_hosts() {
    assert_eq!(
        render_markdown("http://[::1]:8080/q"),
        p("<a href=\"http://[::1]:8080/q\">http://[::1]:8080/q</a>")
    );
    // markdown-it 15.0.1 (#1204): brackets stay brackets in any link.
    assert_eq!(
        render_markdown("[x](http://[::1]/a)"),
        p("<a href=\"http://[::1]/a\">x</a>")
    );
}

#[test]
fn markdown_it_15_code_span_after_an_unclosed_label() {
    // markdown-it 15.0.1 (#1201).
    assert_eq!(
        render_markdown("[foo `bar` baz`"),
        p("[foo <code>bar</code> baz`")
    );
}

#[test]
fn markdown_it_15_backslash_before_a_space_in_a_destination() {
    // markdown-it 15.0.0 (#1188): the backslash is literal, the space ends it.
    assert_eq!(
        render_markdown("[a](/url\\ )"),
        p("<a href=\"/url%5C\">a</a>")
    );
}

#[test]
fn markdown_it_15_reference_labels_hold_at_most_999_characters() {
    // markdown-it 15.0.3 (CommonMark §4.7).
    let long = "y".repeat(1000);
    assert_eq!(
        render_markdown(&format!("[{long}]: /no\n\n[{long}]")),
        format!("<p>[{long}]: /no</p>\n<p>[{long}]</p>\n")
    );
}
