//! `video` in the sanitizer (studio 0.81, ROADMAP row 190): redrawn, never
//! passed through. The cases are the studio's own
//! (`test/video-clips.test.ts`, "video in the sanitizer").

use super::sanitize_html;

#[test]
fn a_video_keeps_a_usable_src_and_gets_the_safe_attributes() {
    let out = sanitize_html(
        "<video src=\"https://a.example/c.mp4\" autoplay loop muted crossorigin=\"use-credentials\" \
         onplay=\"x()\" controlslist=\"nodownload\" poster=\"https://a.example/p.jpg\" width=\"640\" \
         height=\"abc\"><a href=\"https://a.example/c.mp4\">clip</a></video>",
    );
    assert!(
        out.contains(
            "<video src=\"https://a.example/c.mp4\" poster=\"https://a.example/p.jpg\" width=\"640\" \
             controls=\"\" preload=\"metadata\" playsinline=\"\">"
        ),
        "{out}"
    );
    for gone in [
        "autoplay",
        "loop",
        "muted",
        "crossorigin",
        "onplay",
        "controlslist",
        "height=\"abc\"",
    ] {
        assert!(!out.contains(gone), "{gone}: {out}");
    }
    assert!(
        out.contains("<a href=\"https://a.example/c.mp4\">clip</a></video>"),
        "{out}"
    );
}

#[test]
fn a_video_takes_its_first_usable_source_and_drops_source_and_track() {
    assert_eq!(
        sanitize_html(
            "<video autoplay><source src=\"http://a.example/c.mp4\"><source src=\"https://a.example/c.webm\" \
             type=\"video/webm\"><track src=\"https://a.example/t.vtt\">fallback</video>"
        ),
        "<video src=\"https://a.example/c.webm\" controls=\"\" preload=\"metadata\" playsinline=\"\">fallback</video>"
    );
}

#[test]
fn a_video_with_no_usable_src_is_unwrapped() {
    for src in [
        "http://a.example/c.mp4",
        "javascript:alert(1)",
        "data:video/mp4;base64,AAAA",
        "",
    ] {
        assert_eq!(
            sanitize_html(&format!(
                "<video src=\"{src}\" autoplay><a href=\"https://a.example/c.mp4\">clip</a></video>"
            )),
            "<a href=\"https://a.example/c.mp4\">clip</a>",
            "{src}"
        );
    }
}

#[test]
fn a_relative_src_stays_and_an_http_poster_goes() {
    assert_eq!(
        sanitize_html(
            "<video src=\"/blyg/media/x/y.mp4\" poster=\"http://a.example/p.jpg\">clip</video>"
        ),
        "<video src=\"/blyg/media/x/y.mp4\" controls=\"\" preload=\"metadata\" playsinline=\"\">clip</video>"
    );
    // A relative poster is not https either.
    assert_eq!(
        sanitize_html(
            "<video src=\"/blyg/media/x/y.p.mp4\" poster=\"/blyg/media/x/y.p.jpg\">clip</video>"
        ),
        "<video src=\"/blyg/media/x/y.p.mp4\" controls=\"\" preload=\"metadata\" playsinline=\"\">clip</video>"
    );
}

#[test]
fn input_cannot_forge_the_source_marker() {
    assert_eq!(
        sanitize_html(
            "<video data-vforged=\"0\"><source src=\"https://a.example/c.mp4\"></video><video data-vforged=\"0\">x</video>"
        ),
        "<video src=\"https://a.example/c.mp4\" controls=\"\" preload=\"metadata\" playsinline=\"\"></video>x"
    );
}

#[test]
fn audio_stays_unwrapped() {
    assert_eq!(
        sanitize_html("<audio src=\"https://a.example/a.mp3\" autoplay>song</audio>"),
        "song"
    );
}
