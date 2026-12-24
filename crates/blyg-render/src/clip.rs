//! Small video clips (studio 0.81–0.83, ROADMAP row 190): how a clip is
//! drawn and read as text.
//!
//! - `![alt](clip.mp4)` (the path ends in a video type the studio uploads)
//!   draws as a player that loads nothing until asked, with a link to the
//!   file inside: what a reader that can't play it shows (markdown.ts
//!   `clipPlayer`).
//! - A studio clip uploaded with a poster says so in its own address
//!   (`…/media/{id}/{sha256}.p.mp4`), and the player names the `.p.jpg`
//!   beside it (media-poster.ts `posterUrl`, 0.82): no lookup.
//! - An unplaced clip attachment draws as a player too (util.ts
//!   `attachmentHtml`).
//! - In excerpt text a clip is `[video]` / `[video: alt]`, never the word of
//!   its fallback link (markdown.ts `clipsAsText`).
//!
//! The sanitizer's redraw of a `video` it is handed is in `sanitize.rs`.

use std::sync::OnceLock;

use regex::Regex;

/// markdown.ts `isVideoUrl`: the path of `src`, resolved as WHATWG URL
/// resolves it against a placeholder, ends in `.mp4` or `.webm` (any case).
pub(crate) fn is_video_url(src: &str) -> bool {
    let Ok(base) = url::Url::parse("https://x.invalid/") else {
        return false;
    };
    base.join(src).is_ok_and(|u| has_video_ext(u.path()))
}

/// `/\.(mp4|webm)$/i`.
fn has_video_ext(s: &str) -> bool {
    let lower = |n: usize| {
        s.len()
            .checked_sub(n)
            .and_then(|i| s.get(i..))
            .map(str::to_ascii_lowercase)
    };
    lower(4).as_deref() == Some(".mp4") || lower(5).as_deref() == Some(".webm")
}

/// media-poster.ts `posterUrl`: the poster beside a studio clip that has
/// one (`…/media/{id}/{sha256}.p.{mp4|webm}` → `….p.jpg`), with the clip's
/// query and fragment left off; `None` for any other address.
pub(crate) fn poster_url(src: &str) -> Option<String> {
    static PATH: OnceLock<Regex> = OnceLock::new();
    let path = &src[..src.find(['?', '#']).unwrap_or(src.len())];
    let re = PATH.get_or_init(|| {
        Regex::new(r"/media/[a-z0-9]+/[0-9a-f]{64}\.p\.(mp4|webm)$").expect("poster re")
    });
    let m = re.captures(path)?;
    let ext = m.get(1)?;
    // `.p.` and the extension go; `.p.jpg` takes their place.
    Some(format!("{}.p.jpg", &path[..ext.start() - 3]))
}

/// markdown.ts `clipPlayer`: `src` is already normalized and validated, as
/// an image's is; `alt` is its plain text. Only an integer `width` or
/// `height` is kept (an image's percentage is not a player's size).
pub(crate) fn clip_player(
    src: &str,
    alt: &str,
    width: Option<&str>,
    height: Option<&str>,
) -> String {
    use markdown_it::common::utils::escape_html as esc;
    let integer = |v: &&str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
    let mut size = String::new();
    if let Some(w) = width.filter(integer) {
        size.push_str(&format!(" width=\"{w}\""));
    }
    if let Some(h) = height.filter(integer) {
        size.push_str(&format!(" height=\"{h}\""));
    }
    let href = esc(src);
    let poster = poster_url(src)
        .map(|p| format!(" poster=\"{}\"", esc(&p)))
        .unwrap_or_default();
    let label = if alt.is_empty() { "video" } else { alt };
    format!(
        "<video src=\"{href}\"{poster} controls preload=\"metadata\" playsinline{size}>\
         <a href=\"{href}\">{}</a></video>",
        esc(label)
    )
}

/// util.ts `attachmentHtml`: an attachment shown below an item, a clip as a
/// player (no poster) and anything else as an image with `extra` attributes.
/// `url` and `alt` arrive escaped.
pub(crate) fn attachment_html(url: &str, alt: &str, extra: &str) -> String {
    if has_video_ext(url) {
        let label = if alt.is_empty() { "video" } else { alt };
        format!(
            "<p><video src=\"{url}\" controls preload=\"metadata\" playsinline>\
             <a href=\"{url}\">{label}</a></video></p>"
        )
    } else {
        format!("<p><img src=\"{url}\" alt=\"{alt}\"{extra}></p>")
    }
}

/// markdown.ts `clipsAsText`: each `video` element (found as the studio's
/// `replaceElements` finds them: any case, the name ended by a non-word
/// character, each to the first `</video>`, and once an opener has no
/// closer no later one has either) becomes a space, or with `mark` its
/// name as `markPlain` names an image: ` [video: label] `, or ` [video] `
/// when the fallback says nothing more than "video". Entities stay
/// encoded; the callers decode once, after.
pub(crate) fn clips_as_text(html: &str, mark: bool) -> std::borrow::Cow<'_, str> {
    static TAG: OnceLock<Regex> = OnceLock::new();
    if !html
        .as_bytes()
        .windows(6)
        .any(|w| w.eq_ignore_ascii_case(b"<video"))
    {
        return html.into();
    }
    let tag = TAG.get_or_init(|| Regex::new(r"<[^>]+>").expect("tag re"));
    let lower = html.to_ascii_lowercase();
    let opener = |mut from: usize| loop {
        let i = from + lower.get(from..)?.find("<video")?;
        match lower.as_bytes().get(i + 6) {
            Some(b) if b.is_ascii_alphanumeric() || *b == b'_' => from = i + 1,
            _ => return Some(i),
        }
    };
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    while let Some(at) = opener(from) {
        let Some(open_end) = lower[at..].find('>').map(|g| at + g) else {
            break;
        };
        let Some(close) = lower[open_end + 1..]
            .find("</video>")
            .map(|c| open_end + 1 + c)
        else {
            break;
        };
        out.push_str(&html[from..at]);
        if mark {
            let inner = tag.replace_all(&html[open_end + 1..close], "");
            let label = crate::util::js_trim(&inner);
            if label.is_empty() || label == "video" {
                out.push_str(" [video] ");
            } else {
                out.push_str(&format!(" [video: {label}] "));
            }
        } else {
            out.push(' ');
        }
        from = close + "</video>".len();
    }
    out.push_str(&html[from..]);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poster_names() {
        let sha = "a".repeat(64);
        assert_eq!(
            poster_url(&format!("https://b.example/blyg/media/abc/{sha}.p.mp4")),
            Some(format!("https://b.example/blyg/media/abc/{sha}.p.jpg"))
        );
        assert_eq!(
            poster_url(&format!("https://b.example/media/abc/{sha}.p.mp4?x=1#t=2")),
            Some(format!("https://b.example/media/abc/{sha}.p.jpg"))
        );
        assert_eq!(
            poster_url(&format!("https://b.example/media/abc/{sha}.mp4")),
            None
        );
        assert_eq!(poster_url("https://b.example/clip.p.mp4"), None);
    }

    #[test]
    fn video_paths() {
        assert!(is_video_url("/blyg/media/a.mp4"));
        assert!(is_video_url("https://a.example/x.WEBM?t=1#f"));
        assert!(!is_video_url("https://a.example/x.png?f=a.mp4"));
        assert!(!is_video_url("https://a.example/x.mp4/"));
    }
}
