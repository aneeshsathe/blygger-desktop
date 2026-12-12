//! A heading that opens a generated block names the post (studio 0.78,
//! ROADMAP row 85): `preview.ts`'s `LEADING_HEADING` lets the opening
//! heading sit first inside `<div class="blyg-tk-gen">`, and the studio
//! names the post by it in `[[id]]` labels, cards and titles. Burrow names
//! your posts from their Markdown (`plain_title`, `pick::link_label_md`), so
//! every form of generated text must reduce to its words there: a model's
//! output (`[TK]…[=]…[/TK]`) and pasted generated text (`[TK]impyrt=…[/TK]`,
//! `[TK]impyrt <model>=…[/TK]`, the form a fork of a generated post comes
//! back in).

use blyg_core::model::{Kind, plain_title, published_len};
use blyg_core::pick::link_label_md;

#[test]
fn a_heading_opening_generated_text_names_the_post() {
    for (md, name) in [
        (
            "[TK]a title and a line[=]# A generated title\n\nThe line.[/TK]\n\nMine after.",
            "A generated title",
        ),
        (
            "[TK]impyrt=# A pasted title\n\nThe model's line.[/TK]\n\nMine after.",
            "A pasted title",
        ),
        (
            "[TK]impyrt sample-model=## A pasted *title*\n\nBody.[/TK]",
            "A pasted title",
        ),
        (
            "[TK]IMPYRT = # Spaced and shouted\n\nBody.[/TK]",
            "Spaced and shouted",
        ),
    ] {
        assert_eq!(plain_title(md).as_deref(), Some(name), "{md:?}");
        assert_eq!(link_label_md(md, Kind::Fragment), name, "{md:?}");
    }
}

/// Only an opening heading names it: the studio's label for a post whose
/// own words come first is a quoted excerpt, as for any post without one.
#[test]
fn a_generated_heading_after_your_own_words_is_not_the_name() {
    let md = "Own words first.\n\n[TK]impyrt=## Not the opening heading[/TK]";
    assert_eq!(
        link_label_md(md, Kind::Fragment),
        "“Own words first. Not the opening heading”"
    );
}

/// Pasted generated text is published (its words reach the wire), so it
/// counts toward the length the studio checks, as a model's output does.
#[test]
fn pasted_generated_text_counts_toward_the_length() {
    assert_eq!(published_len("[TK]impyrt=abc[/TK]"), 3);
    assert_eq!(published_len("[TK]impyrt sample-model=abc[/TK]"), 3);
    assert_eq!(published_len("[TK]impyrt[=]abc[/TK]"), 3);
    assert_eq!(published_len("[TK]write[=]abc[/TK]"), 3);
}
