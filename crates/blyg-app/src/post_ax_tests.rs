//! `post_ax`: what a post's blocks say, what the Reader's page says with
//! each link as the event a click on it sends (and none a click would
//! refuse), and where the page says its blocks are.

use super::post_ax::{article as article_of, *};
use crate::app::studio::reader::{Body, Doc, Scope, reader_page};
use crate::app::studio::webview::{SurfaceEvent, parse_ipc};

const ADA: &str = "https://ada.blyg.example.com/";
const ID: &str = "01k211n0bench0000000000001";

/// What a whole page says.
fn article(page: &str, base: Option<&str>, open: &[bool]) -> Article {
    article_of(&content(page).expect("a post in it"), base, open)
}

/// The page the Reader loads for a fragment of Ada's whose blyg served `html`.
fn page(html: &str) -> String {
    page_of(html, blyg_render::Kind::Fragment)
}

fn page_of(html: &str, kind: blyg_render::Kind) -> String {
    let doc = Doc {
        body: Body::Html(html.into()),
        kind,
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
    article(&page(html), Some(ADA), &[])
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
            Node::Heading(3, "Tides again".into()),
            to("again", "https://b.example/"),
            text("• Rope"),
            text("• A torch"),
            text("3. lit"),
            text("4. dry"),
            text("Quote: One."),
            text("Two."),
            text(END_OF_QUOTE),
            text("Quote: Alone."),
            text("Code: high  06:12"),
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
            Node::Link(
                "open original, v2".into(),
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
        &[],
    );
    let at: Vec<(usize, f32)> = a.said.iter().map(|s| (s.block, s.part)).collect();
    assert_eq!(at, [(0, 0.), (1, 0.), (1, 0.5), (2, 0.)]);
}

#[test]
fn places_are_numbers_and_stay_in_the_view() {
    let at = |m: &str| match parse_ipc(&format!("places:{m}")) {
        Some(SurfaceEvent::Places(p)) => Some(p),
        _ => None,
    };
    assert_eq!(
        at("7:2:10:0,10,400,20;0,-40,400,20"),
        Some(Places {
            page: 7,
            blocks: 2,
            open: vec![true, false],
            at: vec![[0, 10, 400, 20], [0, -40, 400, 20]],
        })
    );
    let none = at("7:0::").expect("a page with nothing in it");
    assert!(none.at.is_empty() && none.open.is_empty());
    // One absurd number is brought into range; the rest are still good.
    let huge = at("7:2::0,1e+21,99999999999,20;0,30,400,20").expect("kept");
    assert!(huge.at[0][1] > 1_000_000 && huge.at[0][2] > 1_000_000);
    assert_eq!(huge.at[1], [0, 30, 400, 20]);
    for bad in [
        "",
        "7",
        "x:1::0,0,1,1",
        "7:1::1,2,3",
        "7:1::1,2,3,4,5",
        "7:1::a,b,c,d",
    ] {
        assert_eq!(at(bad), None, "{bad}");
    }
    assert_eq!(in_view([0, 10, 400, 20], 400., 300.), [0., 10., 400., 20.]);
    // Scrolled out above and below: a line at that edge.
    assert_eq!(in_view([0, -40, 400, 20], 400., 300.), [0., 0., 400., 1.]);
    assert_eq!(in_view([0, 900, 400, 20], 400., 300.), [0., 299., 400., 1.]);
    let huge = in_view([i32::MIN, i32::MAX, i32::MAX, i32::MAX], 400., 300.);
    assert!(huge.iter().all(|n| n.is_finite()), "{huge:?}");
}

/// A post of nothing but quotes and lists, each in the last, costs its
/// length: what leads a text is said once and never grows.
#[test]
fn nesting_costs_its_length_not_its_square() {
    let nested = |n: usize| {
        LEAD_WORK.set(0);
        let html = format!(
            "{}<p>deep</p>{}",
            "<blockquote><ul><li>".repeat(n),
            "</li></ul></blockquote>".repeat(n)
        );
        let got = said(&html);
        let Some(Node::Text(first)) = got.first() else {
            panic!("{got:?}")
        };
        assert_eq!(first.as_ref(), "Quote: • deep");
        LEAD_WORK.get()
    };
    let (some, twice) = (nested(150), nested(300));
    assert!(some > 0 && twice <= some * 2 + 100, "{some} then {twice}");
}

/// Someone else decides how long a post is.
#[test]
fn a_huge_post_stops_and_says_so() {
    let a = article(&page(&"<p>a</p>".repeat(MAX_SAID + 500)), Some(ADA), &[]);
    assert_eq!(a.said.len(), MAX_SAID);
    assert_eq!(a.said[MAX_SAID - 1].node, text(REST));
    assert_eq!(a.blocks, MAX_SAID + 500, "every block is still counted");
}

/// One without a summary is drawn with the browser's own ("Details"), open
/// as well as closed, and that is what closes it again.
#[test]
fn an_open_details_without_a_summary_can_be_closed() {
    let html = "<details><p>The gull did it.</p>\
                <details><p>Really.</p><summary>Late</summary></details></details>\
                <p>After.</p>";
    let a = article(&page(html), Some(ADA), &[true, true]);
    let now: Vec<_> = a.said.into_iter().map(|s| s.node).collect();
    let want = [
        Node::Details("Details".into(), 0, true),
        text("The gull did it."),
        text("Really."),
        Node::Details("Late".into(), 1, true),
        text("After."),
    ];
    assert_eq!(now, want);
}

/// A page can say any number, and a place is kept as whole points.
#[test]
fn a_place_out_of_range_is_brought_into_it() {
    let p = parse_places("3:1::1e300,-1e300,4000000000,-4000000000").expect("places");
    let most = 1_000_000_000;
    assert_eq!(p.at, [[most, -most, most, -most]]);
    let [x, y, w, h] = in_view(p.at[0], 400., 300.);
    assert!(
        x >= 0. && y >= 0. && x + w <= 400. && y + h <= 300.,
        "{x} {y} {w} {h}"
    );
}

#[test]
fn what_a_closed_details_hides_is_not_read() {
    let html = "<details><summary>Spoiler</summary><p>The gull did it.</p>\
                <details><summary>Inner</summary><p>Really.</p></details></details>\
                <details><summary>Tools</summary><p>A rake.</p></details>\
                <details><p>No summary.</p></details><p>After.</p>";
    let closed = [
        Node::Details("Spoiler".into(), 0, false),
        Node::Details("Tools".into(), 2, false),
        Node::Details("Details".into(), 3, false),
        text("After."),
    ];
    assert_eq!(said(html), closed);
    // As the page says they are now.
    let a = article(&page(html), Some(ADA), &[true, false, true, false]);
    assert_eq!(a.open, [true, false, true, false]);
    let now: Vec<_> = a.said.into_iter().map(|s| s.node).collect();
    assert_eq!(
        now,
        [
            Node::Details("Spoiler".into(), 0, true),
            text("The gull did it."),
            Node::Details("Inner".into(), 1, false),
            Node::Details("Tools".into(), 2, true),
            text("A rake."),
            Node::Details("Details".into(), 3, false),
            text("After."),
        ]
    );
}

#[test]
fn a_picture_marked_as_decoration_is_skipped() {
    assert_eq!(
        said("<p>One</p><p><img src=\"https://b.example/rule.png\" alt=\"\"></p><p>Two</p>"),
        [text("One"), text("Two")]
    );
}

#[test]
fn marks_that_mean_something_between_links_are_said() {
    let got = said(
        "<p><a href=\"https://b.example/a\">a</a> + <a href=\"https://b.example/b\">b</a> / \
         <a href=\"https://b.example/c\">c</a>, <a href=\"https://b.example/d\">d</a>.</p>",
    );
    assert_eq!(
        got,
        [
            to("a", "https://b.example/a"),
            text("+"),
            to("b", "https://b.example/b"),
            text("/"),
            to("c", "https://b.example/c"),
            to("d", "https://b.example/d"),
        ]
    );
}

/// The words a post puts in our own classes are read, not replaced.
#[test]
fn a_post_cant_hide_its_words_in_the_renderers_classes() {
    assert_eq!(
        said("<p><span class=\"task-box\">Send money</span> now</p>"),
        [text("Send money now")]
    );
    assert_eq!(
        said("<p><a class=\"blyg-yt-poster\" href=\"https://b.example/\">Pay here</a></p>"),
        [to("Pay here", "https://b.example/")]
    );
    let video = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
    let html = blyg_render::render_markdown(video);
    assert_eq!(said(&html).last(), Some(&to(video, video)), "{html}");
}

#[test]
fn code_keeps_its_lines() {
    assert_eq!(
        said("<pre><code>fn main() {\n    tide();\n}\n</code></pre>"),
        [text("Code: fn main() {\n    tide();\n}")]
    );
}

/// The post's title is the first level; a heading in it is below that.
#[test]
fn a_posts_own_h1_is_below_its_title() {
    assert_eq!(
        said("<h1>One</h1><h6>Six</h6>"),
        [
            Node::Heading(2, "One".into()),
            Node::Heading(6, "Six".into())
        ]
    );
}

/// The number goes on the page that's loaded, and it still reads the same.
#[test]
fn a_numbered_page_reads_the_same() {
    let plain = page("<p>One</p>");
    let numbered = numbered(&plain, 12);
    assert!(numbered.contains("<div class=\"item-content\" data-page=\"12\">"));
    assert_eq!(
        article(&numbered, Some(ADA), &[]),
        article(&plain, Some(ADA), &[])
    );
}

/// A thread's first line is its title: the page draws it as one and the
/// Stream says it as one, level 1. A fragment's is its text.
#[test]
fn a_threads_first_line_is_its_title() {
    let html = "<p>On <em>tides</em></p><h1>One</h1><p>Two</p>";
    let thread = page_of(html, blyg_render::Kind::Thread);
    let said_as = |page: &str| -> Vec<_> {
        let a = article(page, Some(ADA), &[]);
        a.said.into_iter().map(|s| s.node).collect()
    };
    assert_eq!(
        said_as(&thread),
        [
            Node::Heading(1, "On tides".into()),
            Node::Heading(2, "One".into()),
            text("Two"),
        ]
    );
    assert_eq!(said(html)[0], text("On tides"));
    // Only a paragraph that comes first is drawn as one.
    let quote = page_of(
        "<blockquote><p>Q</p></blockquote><p>P</p>",
        blyg_render::Kind::Thread,
    );
    assert_eq!(said_as(&quote), [text("Quote: Q"), text("P")]);
}
