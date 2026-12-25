//! Copy + Link's text: a post as plain text for pasting into another app
//! (blygger-studio 0.83 `src/ui/plain-text.ts`, other repo:
//! blygger-studio). The cases are the studio's `test-ui/plain-text.test.ts`
//! (other repo: blygger-studio), ported.

use blyg_render::share_text::{Form, plain_text, text_with_link};

const A: &str = "0123456789abcdefghjkmnpqrs";
const B: &str = "abcdefghjkmnpqrstvwxyz0123";

fn none(_: &str, _: Form) -> Option<String> {
    None
}

#[test]
fn markdown_syntax_is_stripped_to_its_words_paragraph_by_paragraph() {
    let md = "# On maintenance\n\nSome **bold** and _soft_ words, a [link](https://example.com) and `code`.\n\n![a figure](/media/x.png)\n\n- one\n- two";
    assert_eq!(
        plain_text(md, &none),
        "On maintenance\n\nSome bold and soft words, a link and code.\n\none\n\ntwo"
    );
}

#[test]
fn a_quote_directive_becomes_its_passage_or_the_quoted_post() {
    let resolve = |id: &str, form: Form| {
        (id == A && form == Form::Quote).then(|| "The whole quoted item.".to_string())
    };
    assert_eq!(
        plain_text(
            &format!("Before.\n\n![[{A}]]\n> a *chosen*\n> passage\n\nAfter."),
            &resolve
        ),
        "Before.\n\n“a chosen passage”\n\nAfter."
    );
    assert_eq!(
        plain_text(&format!("![[{A}]]\n\nMine."), &resolve),
        "“The whole quoted item.”\n\nMine."
    );
    // Nothing known about it: the quote is left out rather than shown empty.
    assert_eq!(plain_text(&format!("![[{B}]]\n\nMine."), &resolve), "Mine.");
}

#[test]
fn a_passages_lazy_lines_are_part_of_it() {
    assert_eq!(
        plain_text(&format!("![[{A}]]\n> a chosen\npassage\n\nAfter."), &none),
        "“a chosen passage”\n\nAfter."
    );
    assert_eq!(
        plain_text(&format!("![[{A}]]\n> a chosen passage\n>\nMine."), &none),
        "“a chosen passage”\n\nMine."
    );
}

#[test]
fn an_ordinary_blockquote_is_a_quote_too() {
    assert_eq!(
        plain_text("> Someone said\n> this.\n\nI agree.", &none),
        "“Someone said this.”\n\nI agree."
    );
}

#[test]
fn generated_text_is_kept_and_an_ungenerated_scope_is_nothing() {
    assert_eq!(
        plain_text(
            "Mine. [TK]impyrt=A model wrote this.[/TK] Mine again.",
            &none
        ),
        "Mine. A model wrote this. Mine again."
    );
    assert_eq!(
        plain_text("Start. [TK]summarise[=]The summary.[/TK]", &none),
        "Start. The summary."
    );
    assert_eq!(plain_text("Start.[TK]not yet[/TK]", &none), "Start.");
}

#[test]
fn a_link_becomes_the_linked_posts_name_or_its_id() {
    let resolve =
        |id: &str, form: Form| (id == A && form == Form::Link).then(|| "On protocols".to_string());
    assert_eq!(
        plain_text(&format!("See [[{A}]] and [[{B}]]."), &resolve),
        format!("See On protocols and {B}.")
    );
    // The author's label wins (§10.1, #70).
    assert_eq!(
        plain_text(&format!("See [[{A} | the protocol post]]."), &resolve),
        "See the protocol post."
    );
}

#[test]
fn the_grammar_is_inert_inside_code() {
    let resolve = |_: &str, _: Form| Some("resolved".to_string());
    assert_eq!(
        plain_text(&format!("```\n![[{A}]]\n```"), &resolve),
        format!("![[{A}]]")
    );
}

#[test]
fn the_clipboard_shape() {
    assert_eq!(
        text_with_link("Words.", "https://b.example/f/x/"),
        "Words.\n\nhttps://b.example/f/x/"
    );
    assert_eq!(
        text_with_link("", "https://b.example/f/x/"),
        "https://b.example/f/x/"
    );
}
