//! The studio 0.83 render re-sync (docs/RENDER.md, "Studio 0.83.0").
//!
//! Between v0.80.0 and v0.83.0 the studio learned small video clips
//! (ROADMAP row 190): `![alt](clip.mp4)` draws as a player (`clipPlayer`,
//! 0.81), a studio clip stored with a poster names it (`posterUrl`, 0.82),
//! a clip's fallback link is not words of the post (`clipsAsText`), an
//! unplaced clip attachment draws as a player (`attachmentHtml`), and
//! `absolutizeHtml` resolves `poster` too. The cases are the studio's own
//! (`test/video-clips.test.ts`); the parity fixtures hold the rest.

use blyg_render::{
    Attachment, Kind, NoResolver, RenderOpts, absolutize_html, excerpt_from_html, link_label,
    media_html, render_markdown, render_preview,
};

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn a_clip_draws_as_a_player_with_its_link_inside() {
    let html = render_markdown(
        "![The lidar sweep](/blyg/media/abc/def.mp4)\n\n![a photo](/blyg/media/abc/def.png)",
    );
    assert!(
        html.contains(
            "<video src=\"/blyg/media/abc/def.mp4\" controls preload=\"metadata\" playsinline>\
             <a href=\"/blyg/media/abc/def.mp4\">The lidar sweep</a></video>"
        ),
        "{html}"
    );
    assert!(
        html.contains("<img src=\"/blyg/media/abc/def.png\" alt=\"a photo\">"),
        "{html}"
    );
    // The path decides: a query after it doesn't hide the type, and the
    // case of the extension doesn't matter.
    assert_eq!(
        render_markdown("![](https://a.example/x.webm?t=1)"),
        "<p><video src=\"https://a.example/x.webm?t=1\" controls preload=\"metadata\" playsinline>\
         <a href=\"https://a.example/x.webm?t=1\">video</a></video></p>\n"
    );
    assert!(render_markdown("![c](https://a.example/X.MP4)").contains("<video "));
    // A type in the query is not a clip.
    assert!(!render_markdown("![c](https://a.example/x.png?f=a.mp4)").contains("<video"));
}

#[test]
fn a_clips_fallback_text_is_escaped_and_sized_by_integers_only() {
    assert_eq!(
        render_markdown("![Fish & \"chips\" <b>](https://a.example/c.mp4){width=640 height=360}"),
        "<p><video src=\"https://a.example/c.mp4\" controls preload=\"metadata\" playsinline \
         width=\"640\" height=\"360\"><a href=\"https://a.example/c.mp4\">Fish &amp; &quot;chips&quot; \
         &lt;b&gt;</a></video></p>\n"
    );
    // A percentage is an image's size, not a player's.
    assert_eq!(
        render_markdown("![c](https://a.example/c.mp4){width=50% height=200}"),
        "<p><video src=\"https://a.example/c.mp4\" controls preload=\"metadata\" playsinline \
         height=\"200\"><a href=\"https://a.example/c.mp4\">c</a></video></p>\n"
    );
}

#[test]
fn a_studio_clip_with_a_poster_names_it() {
    let src = format!("https://b.example/blyg/media/abc/{SHA}.p.mp4");
    let html = render_markdown(&format!("![c]({src})"));
    assert!(
        html.contains(&format!(
            "<video src=\"{src}\" poster=\"https://b.example/blyg/media/abc/{SHA}.p.jpg\" \
             controls preload=\"metadata\" playsinline>"
        )),
        "{html}"
    );
    // The query and fragment are not carried to the poster.
    let html = render_markdown(&format!(
        "![c](https://b.example/media/abc/{SHA}.p.webm?x=1#t=2)"
    ));
    assert!(
        html.contains(&format!(
            " poster=\"https://b.example/media/abc/{SHA}.p.jpg\" "
        )),
        "{html}"
    );
    // Only the studio's own `.p.` form has one.
    for other in [
        format!("https://b.example/media/abc/{SHA}.mp4"),
        "https://b.example/clip.p.mp4".to_string(),
        format!("https://b.example/media/ABC/{SHA}.p.mp4"),
        "https://b.example/c.mp4".to_string(),
    ] {
        let html = render_markdown(&format!("![c]({other})"));
        assert!(html.contains("<video"), "{html}");
        assert!(!html.contains("poster"), "{html}");
    }
}

#[test]
fn a_clip_in_excerpt_text_is_named_not_read() {
    let html = render_markdown("test\n\n![](https://b.example/c.mp4)");
    assert_eq!(excerpt_from_html(&html, 60), "test [video]");
    let html = render_markdown("test\n\n![the dog](https://b.example/c.mp4)");
    assert_eq!(excerpt_from_html(&html, 60), "test [video: the dog]");
    // The fallback's entities are decoded once, after.
    let html = render_markdown("![fish & chips](https://b.example/c.mp4)");
    assert_eq!(excerpt_from_html(&html, 60), "[video: fish & chips]");
    // A label is the post's words around it, never the word "video".
    let html = render_markdown("Look ![](https://b.example/c.webm) here");
    assert_eq!(
        link_label(&html, blyg_render::ItemKind::Fragment),
        "“Look [video] here”"
    );
}

#[test]
fn an_unplaced_clip_attachment_draws_as_a_player() {
    let media = [
        Attachment {
            key: "media/01j9zq3k4m5n6p7q8r9s0t1m08.mp4".into(),
            alt: Some("clip".into()),
            inline: false,
        },
        Attachment {
            key: "media/01j9zq3k4m5n6p7q8r9s0t1m09.webm".into(),
            alt: None,
            inline: false,
        },
        Attachment {
            key: "media/01j9zq3k4m5n6p7q8r9s0t1m10.png".into(),
            alt: Some("pic".into()),
            inline: false,
        },
    ];
    assert_eq!(
        media_html(&media, "/blyg", ""),
        "<p><video src=\"/blyg/media/01j9zq3k4m5n6p7q8r9s0t1m08.mp4\" controls preload=\"metadata\" playsinline>\
         <a href=\"/blyg/media/01j9zq3k4m5n6p7q8r9s0t1m08.mp4\">clip</a></video></p>\n\
         <p><video src=\"/blyg/media/01j9zq3k4m5n6p7q8r9s0t1m09.webm\" controls preload=\"metadata\" playsinline>\
         <a href=\"/blyg/media/01j9zq3k4m5n6p7q8r9s0t1m09.webm\">video</a></video></p>\n\
         <p><img src=\"/blyg/media/01j9zq3k4m5n6p7q8r9s0t1m10.png\" alt=\"pic\" loading=\"lazy\"></p>"
    );
}

#[test]
fn a_poster_is_made_absolute_like_a_src() {
    assert_eq!(
        absolutize_html(
            "<video src=\"/blyg/media/a/x.p.mp4\" poster=\"/blyg/media/a/x.p.jpg\" controls></video>\
             <p data-poster=\"/keep\"></p>",
            "https://blyg.example.com/blyg/"
        ),
        "<video src=\"https://blyg.example.com/blyg/media/a/x.p.mp4\" \
         poster=\"https://blyg.example.com/blyg/media/a/x.p.jpg\" controls></video>\
         <p data-poster=\"/keep\"></p>"
    );
}

#[test]
fn a_thread_preview_redraws_its_clip_as_the_sanitizer_does() {
    let opts = RenderOpts {
        data_line: false,
        ..RenderOpts::default()
    };
    let r = render_preview(
        "![c](https://a.example/c.mp4){width=640}",
        Kind::Thread,
        &NoResolver,
        &opts,
    );
    assert_eq!(
        r.html,
        "<p><video src=\"https://a.example/c.mp4\" width=\"640\" controls=\"\" preload=\"metadata\" \
         playsinline=\"\"><a href=\"https://a.example/c.mp4\">c</a></video></p>\n"
    );
    // A clip is counted as a video, not an image.
    assert_eq!((r.stats.images, r.stats.videos), (0, 1));
    let r = render_preview(
        "![c](https://a.example/c.mp4)",
        Kind::Fragment,
        &NoResolver,
        &opts,
    );
    assert_eq!((r.stats.images, r.stats.videos), (0, 1));
}
