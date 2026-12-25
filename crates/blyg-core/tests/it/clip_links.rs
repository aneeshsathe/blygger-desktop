//! Link from Clipboard's rules (blygger-studio 0.83 `src/ui/links.ts`,
//! other repo: blygger-studio): a lone http(s) URL is recognised, its
//! trackers are stripped, and it goes in as `[selection](url)` or `<url>`.
//! The cases are the studio's own (`test-ui/editor-links.oracle.test.ts`'s
//! header, other repo: blygger-studio), and the laws it states.

use blyg_core::links::clip::{Inserted, clean_url, insert_link, is_url, link_markdown, link_toast};

#[test]
fn a_url_is_a_lone_http_token() {
    assert!(is_url(" HTTPS://example.com/a "));
    assert!(is_url("http://blyg.example.com"));
    assert!(!is_url("https://"), "a tail is needed");
    assert!(!is_url("see https://example.com"));
    assert!(!is_url("https://example.com/a b"));
    assert!(!is_url("ftp://example.com/"));
    assert!(!is_url("mailto:someone@example.com"));
    assert!(!is_url(""));
}

#[test]
fn trackers_go_and_page_parameters_stay() {
    let c = clean_url("https://example.com/?id=7&ref=x").expect("a URL");
    assert_eq!(c.url, "https://example.com/?id=7");
    assert_eq!(c.removed, 1);

    // Every listed name, any case, and every occurrence counted.
    let c = clean_url(
        "https://blyg.example.com/p?utm_source=a&UTM_Medium=b&fbclid=c&gclid=d&dclid=e\
         &msclkid=f&mc_cid=g&mc_eid=h&igshid=i&si=j&ref_src=k&ref=l&_hsenc=m&_hsmi=n\
         &mkt_tok=o&utm_source=again&page=2#part",
    )
    .expect("a URL");
    assert_eq!(c.url, "https://blyg.example.com/p?page=2#part");
    assert_eq!(c.removed, 16);

    // Near misses are page parameters.
    let c = clean_url("https://example.com/?utm=1&reference=2&sid=3").expect("a URL");
    assert_eq!(c.removed, 0);
    assert_eq!(c.url, "https://example.com/?utm=1&reference=2&sid=3");
}

#[test]
fn a_url_with_only_trackers_loses_its_question_mark() {
    let c = clean_url("https://example.com/a?utm_source=x&utm_campaign=y").expect("a URL");
    assert_eq!(c.url, "https://example.com/a");
    assert_eq!(c.removed, 2);
}

#[test]
fn a_url_with_no_trackers_keeps_its_exact_spelling() {
    for raw in [
        "HTTPS://Example.COM/a?b=1",
        "https://example.com/a?x=%7E&y=a+b",
        "https://example.com",
    ] {
        let c = clean_url(&format!("  {raw}\n")).expect("a URL");
        assert_eq!(c.url, raw, "nothing re-serialised");
        assert_eq!(c.removed, 0);
    }
}

#[test]
fn what_isnt_a_url_is_refused() {
    assert_eq!(clean_url("not a url"), None);
    assert_eq!(clean_url("https://exa mple.com/"), None);
    // URL-shaped, but it doesn't parse.
    assert_eq!(clean_url("https://[nope/"), None);
}

#[test]
fn markdown_escapes_the_label_and_the_destination() {
    assert_eq!(
        link_markdown("https://x.example/a)", "a]b"),
        "[a\\]b](https://x.example/a%29)"
    );
    assert_eq!(
        link_markdown("https://x.example/(a)<b>", "[x]\\"),
        "[\\[x\\]\\\\](https://x.example/%28a%29%3Cb%3E)"
    );
    assert_eq!(
        link_markdown("https://x.example/a", ""),
        "<https://x.example/a>"
    );
}

#[test]
fn insertion_replaces_only_the_selection() {
    let text = "Read this.";
    let url = "https://example.com/?id=7&ref=x";
    let r = insert_link(text, 5, 9, url).expect("a URL");
    assert_eq!(
        r,
        Inserted {
            text: "Read [this](https://example.com/?id=7).".into(),
            caret: "Read [this](https://example.com/?id=7)".len(),
            removed: 1,
            linked: true,
        }
    );
    let r = insert_link(text, 5, 5, "https://example.com/").expect("a URL");
    assert_eq!(r.text, "Read <https://example.com/>this.");
    assert_eq!(r.caret, "Read <https://example.com/>".len());
    assert!(!r.linked);
    assert_eq!(insert_link(text, 5, 9, "this is text"), None);
}

#[test]
fn the_toast_names_what_happened_and_the_count() {
    assert_eq!(link_toast(0, false), "inserted link");
    assert_eq!(link_toast(0, true), "linked selection");
    assert_eq!(link_toast(1, true), "linked selection · 1 tracker removed");
    assert_eq!(link_toast(3, false), "inserted link · 3 trackers removed");
}
