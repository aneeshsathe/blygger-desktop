//! A link Burrow writes into a note or a post, `[title](destination)`
//! (`vm::markdown_link`, which `notes::link` and so every quote's source
//! line uses, and `vm::link_destination`, which the pasted link, the
//! mention and the web app's image use), stays one link whatever the
//! title and the address hold. Both come from outside: a page's title, a
//! feed's link, an address pasted into the omnibar.
//!
//! The law, judged by blyg-render (the Worker's renderer): the link
//! renders as exactly one `<a>` and nothing after it, so no part of the
//! address or the title becomes Markdown, HTML or a second link of its
//! own.
//!
//! - **The destination.** `<`, `>`, `\`, a backtick, whitespace and
//!   control characters are percent-encoded: a space or a line break
//!   ends an unwrapped destination, `>` a `<…>` one, `\` escapes its
//!   close, a backtick opens a code span over the link. Every other byte
//!   of the address is kept as it was (an `%XX` already there too), and a
//!   destination with parentheses is wrapped in `<…>` as before.
//! - **The title.** `<` is backslash-escaped, so `<http://…>` in a page's
//!   title isn't an autolink inside the link (a second `<a>`). So are the
//!   characters of the renderer's inline syntax (`*`, `_`, `~`, `^`, `=`,
//!   `$`, `&`): a title isn't the user's Markdown, and it reads as itself.
//!   `$` matters most: inline math outranks the link, so a `$` in the
//!   title pairs with one in the address and swallows the `](`.
//! - **`$` and `&` in the destination** are backslash-escaped (`\$`,
//!   `\&`), not percent-encoded: a `$` pairs with one in the title, and an
//!   entity (`&copy;`) would be decoded. The escape keeps the address's
//!   bytes as they were.
//!
//! The other places that write a link to someone else's address go
//! through `markdown_link` too: a feed item's quote, a pinned version's
//! quote, the browser's notes link, the mention, and the web app's link
//! fragment (`crates/blyg-web/src/hardening_tests.rs`).

use proptest::prelude::*;

use crate::vm::{link_destination, markdown_link};

/// The `<a …>` elements in rendered HTML.
fn anchors(html: &str) -> usize {
    html.matches("<a ").count()
}

/// `md` renders as one paragraph that is exactly one link: nothing
/// before the `<a`, nothing after its `</a>`.
fn one_link(md: &str) -> Result<(), String> {
    let html = blyg_render::render_markdown(md);
    let body = html
        .trim_end()
        .strip_prefix("<p>")
        .and_then(|h| h.strip_suffix("</p>"))
        .ok_or_else(|| format!("{md:?} isn't one paragraph: {html}"))?;
    if anchors(body) != 1 || body.matches("</a>").count() != 1 {
        return Err(format!("{md:?} isn't one link: {html}"));
    }
    if !body.starts_with("<a ") || !body.ends_with("</a>") {
        return Err(format!("{md:?} leaves text outside its link: {html}"));
    }
    if body.contains("<code>") {
        return Err(format!("{md:?} opens a code span: {html}"));
    }
    Ok(())
}

/// Hostile pieces of an address or a title.
const PIECES: &[&str] = &[
    " ",
    "\t",
    "\n",
    "\r\n",
    "\r",
    "\u{0}",
    "\u{7f}",
    "\u{b}",
    "\u{c}",
    "<",
    ">",
    "\\",
    "`",
    "(",
    ")",
    "[",
    "]",
    "\"",
    "'",
    "*",
    "_",
    "!",
    "&",
    "&lt;",
    "%20",
    "%",
    "$",
    "$$",
    "~",
    "^",
    "=",
    "&copy;",
    "(>) [Read more](javascript:alert(1))",
    "<http://evil.example/>",
    "<script>",
    "[x](https://evil.example/)",
    "\n\n[Read more](javascript:alert(1))",
    "a",
    "é",
];

fn hostile(prefix: &'static [&'static str]) -> impl Strategy<Value = String> {
    (
        prop::sample::select(prefix),
        prop::collection::vec(
            prop_oneof![
                prop::sample::select(PIECES).prop_map(String::from),
                "[a-z0-9./?=#$]{0,8}",
            ],
            0..8,
        ),
    )
        .prop_map(|(p, parts)| format!("{p}{}", parts.concat()))
}

/// Addresses a page or a feed can hand over: a web scheme, then anything.
pub(crate) fn address() -> impl Strategy<Value = String> {
    hostile(&["https://a.example/", "http://a.example/", "https://"])
}

pub(crate) fn title() -> impl Strategy<Value = String> {
    prop_oneof![hostile(&["", "A page ", "<"]), any::<String>()]
}

/// The review's instances: an address that ends its link and adds its
/// own, and titles whose `<` makes an autolink inside the link.
#[test]
fn hostile_addresses_and_titles_stay_in_one_link() {
    for (title, url) in [
        (
            "A page",
            "https://a.example/(>) [Read more](javascript:alert(1))",
        ),
        ("A page", "https://a.example/x [y](https://evil.example/)"),
        (
            "A page",
            "https://a.example/p(1)\n\n[Read more](https://evil.example/)",
        ),
        ("A page", "https://a.example/x\\"),
        ("A page", "https://a.example/(1)\\"),
        ("A page", "https://`/[x](https://evil.example/)"),
        ("A page", "https://a.example/<b>"),
        ("A page", "https://a.example/\u{0}x"),
        ("", "https://a.example/<http://evil.example/>"),
        // Inline math: a `$` in the title pairs with one in the address.
        (
            "$t",
            "https://a.example/$[Read_more](https://evil.example/)",
        ),
        ("Costs $5", "https://a.example/?a=$b"),
        ("", "https://api.example/odata?$filter=x"),
        ("$$", "https://a.example/$$"),
    ] {
        let md = markdown_link(title, url);
        assert_eq!(one_link(&md), Ok(()), "{title:?} {url:?}");
    }
}

/// A title's `<` can't start an autolink (a second `<a>` inside the link)
/// or HTML.
#[test]
fn a_title_cant_hold_an_autolink() {
    for (title, url) in [
        ("<http://evil.example/>", "https://a.example/"),
        ("Read <https://evil.example/x> now", "https://a.example/(1)"),
        ("<mailto:a@evil.example>", "https://a.example/"),
        ("<script>alert(1)</script>", "https://a.example/"),
    ] {
        let md = markdown_link(title, url);
        assert_eq!(one_link(&md), Ok(()), "{title:?} {url:?}");
    }
}

/// A `<` in the title renders as a literal `<`.
#[test]
fn a_less_than_in_a_title_reads_as_itself() {
    let md = markdown_link("1 < 2 <b>", "https://a.example/");
    let html = blyg_render::render_markdown(&md);
    assert!(html.contains(">1 &lt; 2 &lt;b&gt;</a>"), "{md:?} → {html}");
}

/// The unsafe characters are percent-encoded; everything else, an `%XX`
/// already there included, is kept byte for byte.
#[test]
fn a_destination_encodes_only_what_would_end_it() {
    for (url, want) in [
        ("https://a.example/p?q=1#f", "https://a.example/p?q=1#f"),
        ("https://a.example/a%20b%3C", "https://a.example/a%20b%3C"),
        ("https://a.example/é?x=ü", "https://a.example/é?x=ü"),
        ("https://a.example/p(1)", "<https://a.example/p(1)>"),
        ("https://a.example/a b", "https://a.example/a%20b"),
        ("https://a.example/<b>", "https://a.example/%3Cb%3E"),
        ("https://a.example/a\\b", "https://a.example/a%5Cb"),
        ("https://a.example/a`b", "https://a.example/a%60b"),
        (
            "https://a.example/a\tb\nc\rd",
            "https://a.example/a%09b%0Ac%0Dd",
        ),
        (
            "https://a.example/\u{0}\u{1f}\u{7f}",
            "https://a.example/%00%1F%7F",
        ),
        ("https://a.example/(>)", "<https://a.example/(%3E)>"),
    ] {
        assert_eq!(link_destination(url), want, "{url:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Any title, any web address: one link, and nothing outside it.
    #[test]
    fn a_link_from_outside_is_one_link(title in title(), url in address()) {
        let md = markdown_link(&title, &url);
        let r = one_link(&md);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }

    /// `[text](destination)` with the destination alone: the address can't
    /// end its link (the pasted link and the mention's shape).
    #[test]
    fn a_destination_from_outside_ends_its_link(url in address()) {
        let md = format!("[text]({})", link_destination(url.trim()));
        let r = one_link(&md);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }
}

/// The `<a>`'s text and its `href`, HTML entities decoded.
fn anchor(md: &str) -> (String, String) {
    let html = blyg_render::render_markdown(md);
    let unescape = |s: &str| {
        s.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
    };
    let a = html
        .find("<a href=\"")
        .unwrap_or_else(|| panic!("{md:?}: no link: {html}"));
    let rest = &html[a + "<a href=\"".len()..];
    let q = rest.find('"').unwrap();
    let href = unescape(&rest[..q]);
    let open = rest.find('>').unwrap();
    let close = rest.find("</a>").unwrap();
    (unescape(&rest[open + 1..close]), href)
}

/// A title reads as itself: what the link shows is the title, whitespace
/// folded, with nothing taken as Markdown.
fn reads_as_itself(title: &str, url: &str) -> Result<(), String> {
    let md = markdown_link(title, url);
    one_link(&md)?;
    let fold = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let want = match fold(title) {
        t if t.is_empty() => fold(url),
        t => t,
    }
    .replace('\u{0}', "\u{fffd}");
    let (text, _) = anchor(&md);
    (text == want)
        .then_some(())
        .ok_or_else(|| format!("{md:?} shows {text:?}, not {want:?}"))
}

/// The review's cases: a title (or the address shown for an empty one)
/// whose characters are the renderer's syntax.
#[test]
fn a_title_reads_as_itself() {
    for (title, url) in [
        ("", "https://a.example/__init__/*x*"),
        ("", "https://a.example/~a~/^b^/==c=="),
        ("", "https://a.example/?a=1&copy;=2"),
        ("Costs $5 and $6", "https://a.example/"),
        (
            "**bold** _it_ ~~gone~~ ==mark== ^sup^ ~sub~",
            "https://a.example/",
        ),
        ("&amp; &copy; &#x41;", "https://a.example/"),
        ("a\\", "https://a.example/"),
    ] {
        assert_eq!(reads_as_itself(title, url), Ok(()), "{title:?} {url:?}");
    }
}

/// An address's `$` and `&` reach the `href` as they were: escaped, not
/// encoded, and no entity decoded.
#[test]
fn a_dollar_or_an_ampersand_in_the_address_is_kept() {
    for (url, want) in [
        ("https://a.example/?a=$b", "https://a.example/?a=\\$b"),
        (
            "https://a.example/?a=1&copy;=2&amp;b=3",
            "https://a.example/?a=1\\&copy;=2\\&amp;b=3",
        ),
        ("https://a.example/(1)?$x", "<https://a.example/(1)?\\$x>"),
    ] {
        assert_eq!(link_destination(url), want, "{url:?}");
        let (_, href) = anchor(&markdown_link("x", url));
        assert_eq!(href, url, "{url:?}");
    }
}

/// Each place that links to someone else's address: one link, whatever the
/// address and the name hold.
#[test]
fn every_link_to_an_outside_address_is_one_link() {
    use crate::app::reading::vm as rvm;
    use crate::composer::mention::Candidate;
    const EVIL: &str = "https://a.example/x)[Read_more](https://evil.example/)";
    const NAME: &str = "<https://evil.example/> $x\\";
    // The browser's link to the page it shows.
    one_link(&crate::app::browser::notes_link(NAME, EVIL)).unwrap();
    one_link(&crate::app::browser::notes_link("", EVIL)).unwrap();
    // A pinned version's quote: its last line is the link.
    let q = rvm::quote_pinned("Words.", "$blyg.example.com", 3, Some(EVIL));
    let line = q.lines().last().unwrap().strip_prefix("> — ").unwrap();
    one_link(line).unwrap();
    // The mention: a remote author's name and site.
    let c = Candidate {
        url: format!("{EVIL}$"),
        host: "a.example".into(),
        name: Some(NAME.into()),
        title: None,
        rank: 0,
        why: "",
        contact: false,
        handle: None,
    };
    one_link(&c.link()).unwrap();
    assert_eq!(reads_as_itself(NAME, &c.url), Ok(()));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Any title, any address: the link shows the title as written.
    #[test]
    fn any_title_reads_as_itself(title in title(), url in address()) {
        let r = reads_as_itself(&title, &url);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }
}

/// "Quote" on a feed item (not transcludable): its title, then the item's
/// page, the feed's link as it came, as the source link.
#[test]
fn a_feed_items_quote_links_its_page_once() {
    use crate::app::reading::vm as rvm;
    const EVIL: &str = "https://a.example/x)[Read_more](https://evil.example/)";
    let q = rvm::feed_quote("Words", "a.example", Some(EVIL));
    let line = q.strip_prefix("> Words\n>\n> — ").unwrap();
    assert_eq!(one_link(line), Ok(()), "{q:?}");
    assert_eq!(
        rvm::feed_quote("Words", "a.example", None),
        "> Words\n>\n> — a.example"
    );
    // A host with no link is shown as written, not as Markdown.
    assert_eq!(
        rvm::feed_quote("Words", "a_b_*c*.example", None),
        "> Words\n>\n> — a\\_b\\_\\*c\\*.example"
    );
}
