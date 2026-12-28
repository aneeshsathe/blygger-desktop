//! --- video clips --- The Reading screen's policy lets a clip play: media
//! over https, as its images already load, and nothing over http or from
//! anywhere else.

use crate::shell::{csp, reader_csp};

/// `policy`'s directive `name`, as written.
fn directive<'a>(policy: &'a str, name: &str) -> Vec<&'a str> {
    policy
        .split(';')
        .map(str::trim)
        .filter(|d| d.split_whitespace().next() == Some(name))
        .collect()
}

#[test]
fn the_reading_page_plays_clips_over_https_only() {
    let reader = reader_csp("n0nce");
    assert_eq!(
        directive(&reader, "media-src"),
        ["media-src https:"],
        "{reader}"
    );
    // Images load from the same hosts, and the rest of the policy is as it was.
    assert_eq!(
        directive(&reader, "img-src"),
        ["img-src https: data:"],
        "{reader}"
    );
    for kept in [
        "default-src 'none'",
        "style-src 'unsafe-inline'",
        "font-src data:",
        "frame-src https://www.youtube-nocookie.com https://youtube-nocookie.com",
        "script-src 'nonce-n0nce'",
        "connect-src 'none'",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
    ] {
        assert_eq!(
            directive(&reader, kept.split(' ').next().unwrap()),
            [kept],
            "{reader}"
        );
    }
    // The author's own preview plays from anywhere, as before.
    assert_eq!(directive(&csp("n0nce"), "media-src"), ["media-src *"]);
}
