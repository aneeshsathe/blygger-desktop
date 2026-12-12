//! The studio 0.78 render re-sync (docs/RENDER.md, "Studio 0.78.2").
//!
//! Between v0.75.0 and 0.78.2 the render-pipeline modules the studio touched
//! are `markdown.ts` (four markdown-it plugins), `link-label.ts` and
//! `preview.ts` (`LEADING_HEADING`). The parity fixtures hold every case;
//! these name each rule in one place, so a failure reads as the rule it
//! breaks.

use blyg_render::{ItemKind, anchor_label, link_label, render_markdown};

fn p(html: &str) -> String {
    format!("<p>{html}</p>\n")
}

#[test]
fn superscript_subscript_and_highlight() {
    // markdown-it-sup 2.0.0, markdown-it-sub 2.0.0, markdown-it-mark 4.0.0.
    assert_eq!(
        render_markdown("E = mc^2^, H~2~O and ==this=="),
        p("E = mc<sup>2</sup>, H<sub>2</sub>O and <mark>this</mark>")
    );
}

#[test]
fn a_stray_tilde_or_caret_stays_as_typed() {
    // No unescaped space inside, so "~5 or ~10" is text (studio CHANGELOG 0.78.0).
    assert_eq!(render_markdown("~5 or ~10 minutes"), p("~5 or ~10 minutes"));
    assert_eq!(render_markdown("x^a b^ and ^^"), p("x^a b^ and ^^"));
    // An escaped space is allowed, and unescaped in the output.
    assert_eq!(render_markdown("x^a\\ b^"), p("x<sup>a b</sup>"));
}

#[test]
fn sup_and_sub_hold_plain_text_only() {
    // The plugins push one text token: markup inside stays literal, while
    // what the inline parser skips as a whole (a code span) is not searched
    // for the closing marker.
    assert_eq!(render_markdown("^*a*^"), p("<sup>*a*</sup>"));
    assert_eq!(render_markdown("x^`c^d`^"), p("x<sup>`c^d`</sup>"));
}

#[test]
fn formatting_nests_with_emphasis_and_strike() {
    assert_eq!(
        render_markdown("**x^2^** ==*em*== ~~H~2~O~~"),
        p("<strong>x<sup>2</sup></strong> <mark><em>em</em></mark> <s>H<sub>2</sub>O</s>")
    );
    // A single tilde is never strike (it is `~~`), and now a subscript.
    assert_eq!(render_markdown("~single~"), p("<sub>single</sub>"));
}

#[test]
fn code_protects_the_new_syntax() {
    assert_eq!(
        render_markdown("`x^2^ ==a== H~2~O`"),
        p("<code>x^2^ ==a== H~2~O</code>")
    );
}

#[test]
fn task_list_items_show_a_box() {
    // task-lists.ts: a text glyph in a span, the item classed `task`.
    assert_eq!(
        render_markdown("- [ ] open\n- [x] done\n- [X] done too\n- plain"),
        "<ul>\n<li class=\"task\"><span class=\"task-box\">☐</span> open</li>\n\
         <li class=\"task\"><span class=\"task-box\">☑</span> done</li>\n\
         <li class=\"task\"><span class=\"task-box\">☑</span> done too</li>\n\
         <li>plain</li>\n</ul>\n"
    );
    // Only an item's first paragraph, and only with the space after `]`.
    assert_eq!(
        render_markdown("- [x]no space\n- \\[ ] escaped"),
        "<ul>\n<li>[x]no space</li>\n<li>[ ] escaped</li>\n</ul>\n"
    );
    assert_eq!(render_markdown("[ ] not a list"), p("[ ] not a list"));
}

#[test]
fn a_loose_task_item_keeps_its_paragraph() {
    assert_eq!(
        render_markdown("- [ ] one\n\n- [x] two"),
        "<ul>\n<li class=\"task\">\n<p><span class=\"task-box\">☐</span> one</p>\n</li>\n\
         <li class=\"task\">\n<p><span class=\"task-box\">☑</span> two</p>\n</li>\n</ul>\n"
    );
}

#[test]
fn author_sized_images() {
    // image-size.ts (spec §16.10): width, then height, whatever the order written.
    assert_eq!(
        render_markdown("![a](/a.png){width=33%} ![b](/b.png){ height=7  width=8 }"),
        p(
            "<img src=\"/a.png\" alt=\"a\" width=\"33%\"> <img src=\"/b.png\" alt=\"b\" width=\"8\" height=\"7\">"
        )
    );
    assert_eq!(
        render_markdown("![t](/t.png \"T\"){height=200}"),
        p("<img src=\"/t.png\" alt=\"t\" title=\"T\" height=\"200\">")
    );
}

#[test]
fn any_other_attribute_block_stays_literal() {
    for tail in [
        "{width=33px}",
        "{width=0}",
        "{width=0%}",
        "{width=}",
        "{width=1 width=2}",
        "{.class}",
        "{Width=10}",
        "{width=1.5}",
        "{width=10 alt=x}",
    ] {
        assert_eq!(
            render_markdown(&format!("![a](/a.png){tail}")),
            p(&format!("<img src=\"/a.png\" alt=\"a\">{tail}")),
            "{tail}"
        );
    }
    // Only straight after the image.
    assert_eq!(
        render_markdown("![a](/a.png) {width=10}"),
        p("<img src=\"/a.png\" alt=\"a\"> {width=10}")
    );
}

#[test]
fn a_generated_blocks_opening_heading_names_the_post() {
    // preview.ts LEADING_HEADING (studio 0.78.0, ROADMAP row 85).
    let html =
        "<div class=\"blyg-tk-gen\"><h2>A generated <em>title</em></h2>\n<p>Body.</p>\n</div>\n";
    assert_eq!(anchor_label(html).as_deref(), Some("A generated title"));
    assert_eq!(link_label(html, ItemKind::Fragment), "A generated title");
    // Only the generated wrapper itself, once, and only when it opens the post.
    assert_eq!(
        anchor_label("<div class=\"blyg-tk-gen other\"><h2>No</h2></div>").as_deref(),
        Some("“No”")
    );
    assert_eq!(
        anchor_label(
            "<p>Own words first.</p>\n<div class=\"blyg-tk-gen\"><h2>Later</h2>\n</div>\n"
        )
        .as_deref(),
        Some("“Own words first. Later”")
    );
}
