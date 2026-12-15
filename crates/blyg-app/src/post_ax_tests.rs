//! `post_ax`: what a post's blocks say, what the Reader's page says with
//! each link as the event a click on it sends (and none a click would
//! refuse), and where the page says its blocks are.

use super::post_ax::*;
use crate::app::studio::reader::{Body, Doc, Scope, reader_page};
use crate::app::studio::webview::{SurfaceEvent, parse_ipc};

const ADA: &str = "https://ada.blyg.example.com/";
const ID: &str = "01k211n0bench0000000000001";

/// The page the Reader loads for a post of Ada's whose blyg served `html`.
fn page(html: &str) -> String {
    let doc = Doc {
        body: Body::Html(html.into()),
        kind: blyg_render::Kind::Thread,
        base: Some(ADA.into()),
        media: Vec::new(),
        scope: Scope::Remote {
            origin: ADA.into(),
            id: "01k2ada0t1des0000000000001".into(),
        },
        generation: Vec::new(),
    };
    reader_page(html, &doc, 19.)
}

fn said(html: &str) -> Vec<Node<SurfaceEvent>> {
    article(&page(html), Some(ADA))
        .said
        .into_iter()
        .map(|s| s.node)
        .collect()
}

fn text(s: &str) -> Node<SurfaceEvent> {
    Node::Text(s.into())
}

fn to(name: &str, url: &str) -> Node<SurfaceEvent> {
    Node::Link(name.into(), SurfaceEvent::OpenUrl(url.into()))
}

#[test]
fn a_paragraph_is_its_text_and_links_in_turn() {
    assert_eq!(
        said(
            "<p>See <a href=\"https://b.example/x?a=1&amp;b=2\">the <em>tide</em> table</a>, \
             <a href=\"/notes\">notes</a> &amp; <strong>more</strong>.</p>"
        ),
        [
            text("See"),
            to("the tide table", "https://b.example/x?a=1&b=2"),
            to("notes", "https://ada.blyg.example.com/notes"),
            text("& more."),
        ]
    );
}

#[test]
fn headings_lists_quotes_and_code_are_said_in_words() {
    assert_eq!(
        said(
            "<h2>Tides <a href=\"https://b.example/\">again</a></h2>\n\
             <ul><li>Rope</li><li><p>A torch</p><ol start=\"3\"><li>lit</li><li>dry</li></ol></li></ul>\n\
             <blockquote><p>One.</p><p>Two.</p></blockquote>\n\
             <blockquote><p>Alone.</p></blockquote>\n\
             <pre><code>high  06:12\n</code></pre>\n<hr>\n\
             <table><thead><tr><th>Day</th><th>High</th></tr></thead><tbody><tr><td>Mon</td><td>4.1</td></tr></tbody></table>"
        ),
        [
            Node::Heading(2, "Tides again".into()),
            to("again", "https://b.example/"),
            text("• Rope"),
            text("• A torch"),
            text("3. lit"),
            text("4. dry"),
            text("Quote: One."),
            text("Two."),
            text(END_OF_QUOTE),
            text("Quote: Alone."),
            text("Code: high 06:12"),
            text("Day, High"),
            text("Mon, 4.1"),
        ]
    );
}

/// A list first in a quote, or in a list's item, keeps the right words.
#[test]
fn a_list_that_comes_first_keeps_what_leads_it() {
    assert_eq!(
        said("<blockquote><ul><li>Rope</li><li>Torch</li></ul></blockquote>"),
        [text("Quote: • Rope"), text("• Torch"), text(END_OF_QUOTE)]
    );
    assert_eq!(
        said("<ul><li><ul><li>Rope</li></ul></li></ul>"),
        [text("• Rope")]
    );
}

#[test]
fn pictures_say_their_description_or_that_there_is_none() {
    assert_eq!(
        said(
            "<p><img src=\"https://b.example/a.png\" alt=\"A chart\"></p>\
             <p><img src=\"https://b.example/b.png\"></p>\
             <p><a href=\"https://b.example/c\"><img src=\"https://b.example/c.png\" alt=\"The bay\"></a></p>"
        ),
        [
            Node::Image("A chart".into()),
            Node::Image(NO_ALT.into()),
            to("The bay", "https://b.example/c"),
        ]
    );
}

#[test]
fn small_marks_read_as_the_page_shows_them() {
    assert_eq!(said("<p>x<sup>2</sup> &lt; 3</p>"), [text("x² < 3")]);
    assert_eq!(said("<p>👍</p>"), [text("👍")], "an emoji is something");
    assert_eq!(
        said("<ul><li><span class=\"task-box\">☑</span> Rope</li></ul>"),
        [text("• Done: Rope")]
    );
}

/// A quote box's footer has the page's two clicks: its name opens the
/// profile, "open original" the quoted post at its version.
#[test]
fn a_quote_boxs_links_are_its_clicks() {
    let got = said(&format!(
        "<blockquote class=\"blyg-transclusion\" data-blyg-id=\"{ID}\" data-blyg-version=\"2\" \
         data-blyg-origin=\"https://lin.blyg.example.com/\"><p>Three things.</p></blockquote><p>Mine.</p>"
    ));
    assert_eq!(
        got,
        [
            text("Quote: Three things."),
            text("quoted from"),
            Node::Link(
                "lin.blyg.example.com".into(),
                SurfaceEvent::OpenOrigin("https://lin.blyg.example.com/".into())
            ),
            text("· v2 ·"),
            Node::Link(
                "open original".into(),
                SurfaceEvent::OpenQuote {
                    origin: "https://lin.blyg.example.com/".into(),
                    id: ID.into(),
                    version: Some(2),
                }
            ),
            text("Mine."),
        ]
    );
}

/// A post can't offer a press its click would refuse, nor pass its own
/// words off as the app's controls.
#[test]
fn a_hostile_post_gets_no_link_a_click_refuses() {
    for href in [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "file:///etc/hosts",
        "data:text/html,x",
        "blygger://open?x=1",
        "https://www.youtube-nocookie.com/embed/abc",
    ] {
        let got = said(&format!("<p><a href=\"{href}\">press me</a></p>"));
        assert_eq!(got, [text("press me")], "{href}");
    }
    let got = said(
        "<p><span class=\"blyg-qorigin\" data-blyg-origin=\"https://b.example/\">Ada</span> \
         <span class=\"blyg-qopen\">open original</span><script>x</script></p></div></article><p>after</p>",
    );
    assert!(
        got.iter().all(|n| matches!(n, Node::Text(_))),
        "only text: {got:?}"
    );
    assert_eq!(got.last(), Some(&text("after")), "nothing is cut off");
}

/// Each node is placed by the page's child element it is in.
#[test]
fn nodes_know_their_block() {
    let a = article(
        &page("<p>One</p>\n<ul><li>a</li><li>b</li></ul>\n<p>Two</p>"),
        Some(ADA),
    );
    let at: Vec<(usize, f32)> = a.said.iter().map(|s| (s.block, s.part)).collect();
    assert_eq!(at, [(0, 0.), (1, 0.), (1, 0.5), (2, 0.)]);
}

#[test]
fn places_are_numbers_and_stay_in_the_view() {
    assert_eq!(
        parse_ipc("places:0,10,400,20;0,-40,400,20"),
        Some(SurfaceEvent::Places(vec![
            [0, 10, 400, 20],
            [0, -40, 400, 20]
        ]))
    );
    assert_eq!(parse_ipc("places:"), Some(SurfaceEvent::Places(vec![])));
    for bad in [
        "places:1,2,3",
        "places:1,2,3,4,5",
        "places:a,b,c,d",
        "places:;",
    ] {
        assert_eq!(parse_ipc(bad), None, "{bad}");
    }
    assert_eq!(in_view([0, 10, 400, 20], 400., 300.), [0., 10., 400., 20.]);
    // Scrolled out above and below: a line at that edge.
    assert_eq!(in_view([0, -40, 400, 20], 400., 300.), [0., 0., 400., 1.]);
    assert_eq!(in_view([0, 900, 400, 20], 400., 300.), [0., 299., 400., 1.]);
    let huge = in_view([i32::MIN, i32::MAX, i32::MAX, i32::MAX], 400., 300.);
    assert!(huge.iter().all(|n| n.is_finite()), "{huge:?}");
}
