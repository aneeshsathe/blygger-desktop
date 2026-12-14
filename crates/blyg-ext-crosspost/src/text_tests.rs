//! A backslash escape (CommonMark: a backslash before ASCII punctuation)
//! reads as the character it escapes, in a link's text and outside one:
//! Burrow writes outside titles escaped (`[jane\_doe](…)`), and a
//! cross-post is plain text.

use super::*;

#[test]
fn escaped_punctuation_reads_as_itself() {
    for (md, want) in [
        ("By [jane\\_doe](https://a.example/)", "By jane_doe"),
        ("[Tom \\& Jerry](https://a.example/)", "Tom & Jerry"),
        (
            "[Tide tables \\[2026\\]](https://a.example/)",
            "Tide tables [2026]",
        ),
        (
            "[a \\$5 \\*deal\\*](https://a.example/?a=\\$b) ok",
            "a $5 *deal* ok",
        ),
        ("Costs \\$5 and \\*not\\* bold", "Costs $5 and *not* bold"),
        ("a \\\\ b", "a \\ b"),
        // Before anything but ASCII punctuation, a backslash is a backslash.
        ("C:\\Users and \\é", "C:\\Users and \\é"),
    ] {
        assert_eq!(plain(md), want, "{md:?}");
    }
}

/// A destination in `<…>` (one with parentheses) ends at its `>`, not at
/// the first `)` inside it.
#[test]
fn a_wrapped_destination_is_skipped_whole() {
    assert_eq!(
        plain("See [the tide](<https://a.example/wiki/Tide_(sea)>) here."),
        "See the tide here."
    );
}
