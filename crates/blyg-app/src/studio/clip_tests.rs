//! --- video clips --- The desktop plays a clip where the studio does: in
//! the reader, in a quoted post from another blyg, and in the author's own
//! preview. A player has `controls`, loads only its metadata, plays inline,
//! and never starts, loops or mutes itself; one with no https source keeps
//! only its fallback.

use std::cell::RefCell;

use blyg_core::{Backend, RemoteMedia};
use blyg_render::{Kind, Resolution, Resolver};

use super::reader::{Body, Doc, Scope, origin_base, reader_page};
use super::resolver::StoreResolver;
use super::sanitize::{sanitize, sanitize_at};

const SRC: &str = "https://blyg.example.com/media/01k2/aaaa.p.mp4";
const POSTER: &str = "https://blyg.example.com/media/01k2/aaaa.p.jpg";

/// A clip as a hostile page might write it.
fn hostile_clip() -> String {
    format!(
        "<p><video src=\"{SRC}\" poster=\"{POSTER}\" autoplay loop muted \
         onplay=\"alert(1)\" preload=\"auto\" width=\"640\">\
         <source src=\"https://x.example.com/b.mp4\"><track src=\"https://x.example.com/b.vtt\">\
         <a href=\"{SRC}\">a walk</a></video></p>"
    )
}

/// The open tag of the one `<video>` in `html`.
fn player(html: &str) -> &str {
    let at = html
        .find("<video")
        .unwrap_or_else(|| panic!("no player: {html}"));
    let end = html[at..].find('>').expect("an open tag") + at;
    assert_eq!(html.matches("<video").count(), 1, "{html}");
    &html[at..=end]
}

/// A player that keeps only what's safe: its own source and poster, and
/// `controls preload="metadata" playsinline`, whatever the page said.
fn assert_safe_player(html: &str, src: &str, poster: &str) {
    let tag = player(html);
    for kept in [
        format!("src=\"{src}\""),
        format!("poster=\"{poster}\""),
        "controls".into(),
        "preload=\"metadata\"".into(),
        "playsinline".into(),
    ] {
        assert!(tag.contains(&kept), "{kept}: {tag}");
    }
    for gone in ["autoplay", "loop", "muted", "onplay", "preload=\"auto\""] {
        assert!(!tag.contains(gone), "{gone}: {tag}");
    }
    for gone in ["<source", "<track", "<audio", "blyg-clip", "onplay"] {
        assert!(!html.contains(gone), "{gone}: {html}");
    }
}

fn remote_doc(media: Vec<RemoteMedia>) -> Doc {
    Doc {
        body: Body::Html(String::new()),
        kind: Kind::Fragment,
        base: origin_base("https://blyg.example.com"),
        media,
        scope: Scope::Remote {
            origin: "https://blyg.example.com/".into(),
            id: "01k2c11p".into(),
        },
        generation: Vec::new(),
    }
}

#[test]
fn the_reader_plays_a_clip_with_only_safe_attributes() {
    let page = reader_page(&hostile_clip(), &remote_doc(Vec::new()), 17.0);
    assert_safe_player(&page, SRC, POSTER);
    // Its fallback stays inside it, for a WebView that can't play it.
    assert!(page.contains("a walk"), "{page}");
    // The page's policy lets it load, over https only.
    assert!(page.contains("media-src https:;"), "{page}");
    assert!(!page.contains("media-src &#39;none&#39;"), "{page}");
}

#[test]
fn an_attached_clip_plays_with_its_poster() {
    let page = reader_page(
        "<p>Low tide.</p>",
        &remote_doc(vec![RemoteMedia {
            url: SRC.into(),
            alt: Some("the harbour".into()),
        }]),
        17.0,
    );
    assert_safe_player(&page, SRC, POSTER);
    assert!(page.contains("the harbour"), "{page}");
}

#[test]
fn a_clip_without_an_https_source_keeps_only_its_fallback() {
    for (src, why) in [
        ("http://blyg.example.com/media/01k2/aaaa.mp4", "http"),
        ("javascript:alert(1)", "javascript:"),
        ("data:video/mp4;base64,AAAA", "data:"),
        ("blob:https://blyg.example.com/1", "blob:"),
    ] {
        let html = format!(
            "<p>Before.</p><video src=\"{src}\" poster=\"{POSTER}\" controls>\
             <a href=\"https://blyg.example.com/f/01k2/\">the walk</a></video><p>After.</p>"
        );
        for out in [
            sanitize(&html),
            sanitize_at(&html, "https://blyg.example.com"),
        ] {
            assert!(!out.contains("<video"), "{why}: no empty player: {out}");
            assert!(!out.contains(src), "{why}: {out}");
            assert!(out.contains("the walk"), "{why}: its fallback stays: {out}");
            assert!(out.contains("Before.") && out.contains("After."), "{out}");
        }
    }
    // No source at all.
    let out = sanitize("<video controls><a href=\"https://blyg.example.com/\">a walk</a></video>");
    assert!(!out.contains("<video") && out.contains("a walk"), "{out}");
    // A relative source on a blyg served over http becomes http: no player.
    let out = sanitize_at(
        "<video src=\"/media/01k2/aaaa.mp4\" controls>a walk</video>",
        "http://blyg.example.com",
    );
    assert!(!out.contains("<video") && out.contains("a walk"), "{out}");
    // An http poster goes; the clip still plays.
    let out = sanitize(&format!(
        "<video src=\"{SRC}\" poster=\"http://blyg.example.com/p.jpg\" controls></video>"
    ));
    assert!(player(&out).contains(&format!("src=\"{SRC}\"")), "{out}");
    assert!(!out.contains("poster="), "{out}");
}

#[test]
fn a_quoted_clip_from_another_blyg_plays() {
    let fake = crate::fake::FakeBackend::with_timing(crate::fake::Timing::instant());
    let id = fake.add_clip_post().expect("the clip post");
    let mut rows = fake.reading_with_id(&id);
    assert_eq!(rows.len(), 1);
    // As an older studio stored it: relative addresses, and an autoplay.
    let origin = rows[0].origin.trim_end_matches('/').to_string();
    rows[0].content_html = "<p>Low tide.</p><p><video src=\"/media/01k2/aaaa.p.mp4\" \
         poster=\"/media/01k2/aaaa.p.jpg\" autoplay muted controls>\
         <a href=\"/media/01k2/aaaa.p.mp4\">the harbour</a></video></p>"
        .into();
    let r = StoreResolver::new(Vec::new(), rows, &[], "/blyg");
    let Resolution::Found(found) = r.resolve(id.as_str()) else {
        panic!("the quoted post resolves")
    };
    assert_safe_player(
        &found.content_html,
        &format!("{origin}/media/01k2/aaaa.p.mp4"),
        &format!("{origin}/media/01k2/aaaa.p.jpg"),
    );
}

#[test]
fn the_clip_posts_own_html_plays_in_the_reader() {
    let fake = crate::fake::FakeBackend::with_timing(crate::fake::Timing::instant());
    let id = fake.add_clip_post().expect("the clip post");
    let row = fake.reading_with_id(&id).pop().expect("its row");
    assert!(row.origin.starts_with("https://") && row.origin.contains("blyg.example.com"));
    let mut doc = remote_doc(Vec::new());
    doc.base = origin_base(&row.origin);
    let page = reader_page(&row.content_html, &doc, 17.0);
    let tag = player(&page);
    assert!(tag.contains("src=\"https://"), "{tag}");
    assert!(tag.contains("poster=\"https://"), "{tag}");
    assert!(
        tag.contains("controls") && tag.contains("playsinline"),
        "{tag}"
    );
}

#[test]
fn the_preview_plays_a_clip() {
    let fake = crate::fake::FakeBackend::with_timing(crate::fake::Timing::instant());
    let out = super::render_doc(
        &fake,
        None,
        "A walk.\n\n![the harbour](https://blyg.example.com/media/01k2/aaaa.mp4)\n",
    );
    let tag = player(&out.html);
    assert!(
        tag.contains("src=\"https://blyg.example.com/media/01k2/aaaa.mp4\""),
        "{tag}"
    );
    assert!(
        tag.contains("controls") && tag.contains("playsinline"),
        "{tag}"
    );
    assert!(!out.html.contains("autoplay"), "{}", out.html);
    assert!(!out.html.contains("blyg-clip"), "{}", out.html);
}

/// The preview swaps the blyg's own private media for its bytes. A clip's
/// source is never fetched for that (a clip is megabytes, and the check
/// reads it whole); its poster is an image, and is.
#[test]
fn the_preview_never_fetches_a_clip_to_inline_it() {
    let asked = RefCell::new(Vec::new());
    let html = format!(
        "<p><video src=\"{SRC}\" poster=\"{POSTER}\" controls preload=\"metadata\" playsinline>\
         <a href=\"{SRC}\">a walk</a></video></p><p><img src=\"https://blyg.example.com/media/01k2/c.png\"></p>"
    );
    let _ = super::local_media::inline_srcs(&html, |u| {
        asked.borrow_mut().push(u.to_string());
        None
    });
    let asked = asked.into_inner();
    assert!(!asked.iter().any(|u| u == SRC), "{asked:?}");
    assert!(asked.iter().any(|u| u == POSTER), "{asked:?}");
    assert!(
        asked
            .iter()
            .any(|u| u == "https://blyg.example.com/media/01k2/c.png"),
        "{asked:?}"
    );
}

/// The page's click handler sends a click in a quote box to its original
/// post: a click on a clip's controls (in a quote or not) stays in the page.
#[test]
fn a_click_on_a_clip_stays_in_the_page() {
    assert!(
        super::webview::HOST_SCRIPT.contains(
            "if (t.closest(\"a[href]\") || t.closest(\".blyg-yt\") || t.closest(\"video\")) return;"
        ),
        "the click handler lets a player have its clicks"
    );
}
