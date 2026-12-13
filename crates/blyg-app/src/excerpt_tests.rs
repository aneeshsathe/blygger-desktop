//! --- excerpts as written --- Studio 0.80: wherever a post's opening
//! words show, they show as the author wrote them (struck text struck,
//! 10^6^ raised, a formula once, images kept), and blocks quoted from
//! other items are left out, unless the post is only a quote.

use blyg_core::Kind;
use blyg_render::{Block, Span};

use crate::excerpt::blocks;

fn spans(b: &[Block]) -> Vec<Span> {
    fn walk(b: &Block, out: &mut Vec<Span>) {
        match b {
            Block::Para(s) | Block::Heading(_, s) => out.extend(s.iter().cloned()),
            Block::Quote(inner) => inner.iter().for_each(|b| walk(b, out)),
            Block::List { items, .. } => items.iter().flatten().for_each(|b| walk(b, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    b.iter().for_each(|b| walk(b, &mut out));
    out
}

fn text(b: &[Block]) -> String {
    b.iter().map(Block::plain).collect::<Vec<_>>().join("\n")
}

#[test]
fn struck_text_stays_struck() {
    let b = blocks("Specs are for ~~insects~~ agents", "", Kind::Fragment);
    let s = spans(&b);
    let struck: Vec<&str> = s
        .iter()
        .filter(|s| s.strike)
        .map(|s| s.text.as_str())
        .collect();
    assert_eq!(struck, ["insects"], "{s:?}");
}

#[test]
fn a_superscript_stays_raised() {
    let b = blocks("About 10^6^ of them, and H~2~O", "", Kind::Fragment);
    let s = spans(&b);
    assert!(s.iter().any(|s| s.sup && s.text == "6"), "{s:?}");
    assert!(s.iter().any(|s| s.sub && s.text == "2"), "{s:?}");
}

#[test]
fn a_formula_reads_once_as_its_text() {
    let b = blocks("Euler: $e^{i\\pi} + 1 = 0$, done.", "", Kind::Fragment);
    let t = text(&b);
    assert!(!t.contains('$'), "no TeX markup: {t}");
    assert_eq!(t.matches("Euler").count(), 1);
    assert!(spans(&b).iter().all(|s| !s.code), "a formula isn't code");
}

#[test]
fn an_image_only_post_keeps_its_image() {
    let b = blocks(
        "![Seed packets on a sill](https://blyg.example.com/m/a.jpg)",
        "",
        Kind::Fragment,
    );
    assert!(
        b.iter()
            .any(|b| matches!(b, Block::Image { alt, .. } if alt == "Seed packets on a sill")),
        "{b:?}"
    );
}

#[test]
fn quoted_blocks_are_left_out() {
    let md = "A reply\n\n![[01k211n0bench0000000000001]]\n\nMy own words follow the quote.";
    let b = blocks(md, "", Kind::Thread);
    assert!(
        !b.iter().any(|b| matches!(b, Block::Transclusion { .. })),
        "someone else's words: {b:?}"
    );
    assert!(text(&b).contains("My own words"));
    // A partial quote's passage goes with it.
    let md = "![[01k211n0bench0000000000001]]\n> the light stays longest\n\nMine.";
    let t = text(&blocks(md, "", Kind::Thread));
    assert!(!t.contains("light stays"), "{t}");
    assert!(t.contains("Mine."));
}

#[test]
fn a_post_that_only_quotes_keeps_its_quote() {
    let md = "![[01k211n0bench0000000000001]]\n> the light stays longest";
    let b = blocks(md, "", Kind::Thread);
    assert!(!b.is_empty(), "the quote stays");
    assert!(text(&b).contains("the light stays longest"), "{b:?}");
}

/// A post held only as HTML (some feeds): its paragraphs, the baked
/// quotes left out (`blyg_render::strip_transclusion_quotes`).
#[test]
fn html_only_posts_leave_their_baked_quotes_out() {
    let html = "<blockquote class=\"blyg-transclusion\"><p>Lin's words</p></blockquote>\
                <p>Mine, after it.</p>";
    let t = text(&blocks("", html, Kind::Thread));
    assert!(!t.contains("Lin's words"), "{t}");
    assert!(t.contains("Mine, after it."), "{t}");
}

#[test]
fn a_long_post_is_cut_to_its_opening() {
    let md = (0..80)
        .map(|i| format!("Paragraph {i} of a long post."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let b = blocks(&md, "", Kind::Thread);
    assert!(b.len() < 20, "an opening, not the post: {}", b.len());
    assert!(text(&b).starts_with("Paragraph 0"));
}

// ------------------------------------------------------------ the surfaces

/// The [[ picker's rows: the post's own Markdown, after its title.
#[test]
fn picker_rows_render_as_written() {
    let p = blyg_core::Pickable {
        id: "x".into(),
        title: "Garden beds".into(),
        excerpt: "Garden beds Raised, insects agents".into(),
        md: "# Garden beds\n\nRaised, ~~insects~~ agents".into(),
        label: "Garden beds".into(),
        source: blyg_core::PickSource::Mine,
        kind: Kind::Thread,
        version: 1,
        at: String::new(),
        subscription_id: None,
        source_title: None,
    };
    let b = crate::composer::picker::row_blocks(&p);
    assert!(spans(&b).iter().any(|s| s.strike && s.text == "insects"));
    assert!(
        !text(&b).contains("Garden beds"),
        "the title isn't said twice"
    );
}

/// A hover card's excerpt: the post's own words as written.
#[test]
fn hover_cards_render_as_written() {
    use blyg_core::{Item, LocalId, ServerId, Status};
    let item = Item {
        local_id: LocalId("local-x".into()),
        server_id: Some(ServerId("x".into())),
        kind: Kind::Fragment,
        status: Status::Public,
        version: 2,
        dirty: false,
        content_md: "Small gardens\n\nThe ~~old~~ new bench, 10^2^ days on.".into(),
        created: String::new(),
        updated: String::new(),
        server_updated: None,
        permalink: None,
        stub_of: None,
        forked_from: None,
        show_responses: true,
        responses_mode: None,
        pending_sync: false,
        conflict: false,
        highlight: false,
        highlight_mode: None,
    };
    let card = crate::app::hover_card::own_card(&item, false);
    let s = spans(&card.blocks);
    assert!(s.iter().any(|s| s.strike && s.text == "old"), "{s:?}");
    assert!(s.iter().any(|s| s.sup && s.text == "2"), "{s:?}");
}
