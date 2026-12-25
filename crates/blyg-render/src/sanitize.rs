//! The Worker's allowlist sanitizer (`importer/sanitize.ts`, studio 0.32),
//! which its thread preview runs over the walked HTML (`previewTransclusions`)
//! and its public pages run over a thread's baked HTML. It is built on
//! HTMLRewriter, which is lol-html; this uses the same crate, so the output
//! is byte-identical: an untouched element keeps its source bytes, and a
//! removed attribute takes only its own bytes with it.
//!
//! - Listed tags keep listed attributes, `data-blyg-*`, an `<a href>` that is
//!   http(s), mailto or tel, and an `<img src>` that is http(s).
//! - Active, foreign, raw-text and RCDATA elements go with their content.
//! - Any other element is unwrapped: its text and listed children stay.
//!
//! - A `math` element is redrawn from its TeX annotation (`math.rs`).
//! - A `video` element is redrawn from what was checked (studio 0.81,
//!   ROADMAP row 190): `src` (its own, else its first `source` with a usable
//!   one: https or relative, never http), an https `poster`, integer
//!   `width` and `height`, and always `controls preload="metadata"
//!   playsinline`. No usable `src` unwraps it; `source` and `track` go;
//!   its children are sanitized as usual, keeping the fallback link.
//!
//! One addition: `data-line`, the desktop preview's own source-line
//! attribute, is kept (the Worker's preview has none).

use std::cell::RefCell;
use std::rc::Rc;

use lol_html::html_content::{ContentType, Element, EndTag};
use lol_html::{RewriteStrSettings, element, rewrite_str};

const TAGS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "article",
    "aside",
    "b",
    "bdi",
    "bdo",
    "blockquote",
    "br",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "nav",
    "ol",
    "p",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "th",
    "thead",
    "time",
    "tr",
    "u",
    "ul",
    "var",
    "wbr",
];

const DROP: &[&str] = &[
    "script",
    "style",
    "template",
    "noscript",
    "textarea",
    "title",
    "xmp",
    "plaintext",
    "listing",
    "noembed",
    "noframes",
    "iframe",
    "frame",
    "frameset",
    "object",
    "embed",
    "applet",
    "svg",
    "math",
    "select",
    "head",
    "base",
    "link",
    "meta",
    "form",
    // A video's sources are read before it is redrawn (studio 0.81).
    "source",
    "track",
];

const ATTRIBUTES: &[&str] = &[
    "alt", "class", "title", "width", "height", "colspan", "rowspan", "scope", "datetime", "open",
    "dir", "lang",
];

/// `safeUrl`: decode the attribute's entities, then resolve it as WHATWG
/// URL does against a placeholder base, and check the scheme.
fn safe_url(raw: &str, image: bool) -> bool {
    let decoded = html_escape::decode_html_entities(raw);
    let Ok(base) = url::Url::parse("https://import.invalid/") else {
        return false;
    };
    match base.join(&decoded) {
        Ok(u) => {
            let ok: &[&str] = if image {
                &["https", "http"]
            } else {
                &["https", "http", "mailto", "tel"]
            };
            ok.contains(&u.scheme())
        }
        Err(_) => false,
    }
}

/// What studio 0.69 keeps of an `ol`'s `start`: `/^-?\d{1,9}$/` on the
/// trimmed value.
fn integer_start(value: &str) -> bool {
    let v = value.trim();
    let digits = v.strip_prefix('-').unwrap_or(v);
    (1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
}

/// `videoUrl`: a video's address is https, or relative like an image's (it
/// resolves against the reader's own origin); never http. The raw value is
/// what is kept.
fn video_url(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    if crate::util::js_trim(raw).is_empty() {
        return None;
    }
    let decoded = html_escape::decode_html_entities(raw);
    let base = url::Url::parse("https://import.invalid/").ok()?;
    let u = base.join(&decoded).ok()?;
    (u.scheme() == "https").then(|| raw.to_string())
}

/// The videos of one document between the passes: the marker attribute
/// (named with a nonce no input can know) and each video's first usable
/// `source`.
struct Videos {
    marker: String,
    sources: Vec<Option<String>>,
}

/// `collectVideoSources`: the first pass. A `source` comes after the tag
/// it would fill, so each video is marked with its index and its first
/// `source` with a usable `src` is read. `None` (and the input back) when
/// the document holds no `video`, or the rewriter gave up.
fn collect_videos(html: &str) -> (std::borrow::Cow<'_, str>, Option<Videos>) {
    if !html
        .as_bytes()
        .windows(6)
        .any(|w| w.eq_ignore_ascii_case(b"<video"))
    {
        return (html.into(), None);
    }
    let marker = format!("data-v{}", crate::math::nonce());
    #[derive(Default)]
    struct State {
        sources: Vec<Option<String>>,
        open: Vec<usize>,
    }
    let state = Rc::new(RefCell::new(State::default()));
    let (s1, s2) = (state.clone(), state.clone());
    let mark = marker.clone();
    let settings = RewriteStrSettings::new()
        .with_enable_esi_tags(false)
        .append_element_content_handler(element!("video", move |el| {
            let mut st = s1.borrow_mut();
            let index = st.sources.len();
            st.sources.push(None);
            el.set_attribute(&mark, &index.to_string())?;
            // `<video/>` has no children and no end tag to wait for.
            if let Some(handlers) = el.end_tag_handlers() {
                let s = s1.clone();
                let pop: lol_html::EndTagHandler<'static> = Box::new(move |_: &mut EndTag<'_>| {
                    s.borrow_mut().open.pop();
                    Ok(())
                });
                handlers.push(pop);
                st.open.push(index);
            }
            Ok(())
        }))
        .append_element_content_handler(element!("source", move |el| {
            let mut st = s2.borrow_mut();
            let Some(&index) = st.open.last() else {
                return Ok(());
            };
            if st.sources[index].is_none() {
                st.sources[index] = video_url(el.get_attribute("src").as_deref());
            }
            Ok(())
        }));
    let marked = rewrite_str(html, settings);
    let sources = std::mem::take(&mut state.borrow_mut().sources);
    match marked {
        Ok(marked) => (marked.into(), Some(Videos { marker, sources })),
        Err(_) => (html.into(), None),
    }
}

/// `redrawVideo`: every attribute goes, and the element gets back only what
/// was checked; with no usable `src` it is unwrapped.
fn redraw_video(el: &mut Element<'_, '_>, videos: Option<&Videos>) -> lol_html::HandlerResult {
    let from_source = videos.and_then(|v| {
        let index = el.get_attribute(&v.marker)?;
        if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        v.sources.get(index.parse::<usize>().ok()?)?.clone()
    });
    let Some(src) = video_url(el.get_attribute("src").as_deref()).or(from_source) else {
        el.remove_and_keep_content();
        return Ok(());
    };
    let mut kept = vec![("src".to_string(), src)];
    if let Some(poster) = el.get_attribute("poster") {
        let https = html_escape::decode_html_entities(&poster);
        let https = crate::util::js_trim(&https);
        if video_url(Some(&poster)).is_some()
            && https
                .get(..6)
                .is_some_and(|p| p.eq_ignore_ascii_case("https:"))
        {
            kept.push(("poster".into(), poster));
        }
    }
    for name in ["width", "height"] {
        if let Some(value) = el.get_attribute(name) {
            let value = crate::util::js_trim(&value);
            if (1..=5).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()) {
                kept.push((name.into(), value.to_string()));
            }
        }
    }
    let names: Vec<String> = el.attributes().iter().map(|a| a.name()).collect();
    for name in names {
        el.remove_attribute(&name);
    }
    for (name, value) in kept {
        el.set_attribute(&name, &value)?;
    }
    el.set_attribute("controls", "")?;
    el.set_attribute("preload", "metadata")?;
    el.set_attribute("playsinline", "")?;
    Ok(())
}

/// `sanitizeHtml`. A `math` element is never kept: each top-level formula
/// is redrawn from its TeX annotation, or dropped without one (`math.rs`).
/// Nor is a `video`: it is redrawn from what was checked ([`redraw_video`]).
pub(crate) fn sanitize_html(input: &str) -> String {
    let (html, videos) = collect_videos(input);
    let html = &*html;
    let videos = videos.as_ref();
    let (marked, formulas) = crate::math::Formulas::collect(html);
    let math = formulas.as_ref();
    // workerd treats `<esi:include>` as an ordinary tag (no compat flag).
    let settings = RewriteStrSettings::new()
        .with_enable_esi_tags(false)
        .append_element_content_handler(element!("*", |el| {
            let tag = el.tag_name();
            if tag == "video" {
                return redraw_video(el, videos);
            }
            if tag == "math" {
                match crate::math::Formulas::token_for(math, el) {
                    Some(token) => el.replace(&token, ContentType::Text),
                    None => el.remove(),
                }
                return Ok(());
            }
            if DROP.contains(&tag.as_str()) {
                el.remove();
                return Ok(());
            }
            if !TAGS.contains(&tag.as_str()) {
                el.remove_and_keep_content();
                return Ok(());
            }
            let attrs: Vec<(String, String)> = el
                .attributes()
                .iter()
                .map(|a| (a.name(), a.value()))
                .collect();
            for (name, value) in attrs {
                let key = name.to_ascii_lowercase();
                let keep = if key == "href" && tag == "a" {
                    safe_url(&value, false)
                } else if key == "src" && tag == "img" {
                    safe_url(&value, true)
                } else if key == "start" && tag == "ol" {
                    // An ordered list's first number (studio 0.69, #114,
                    // spec §16.15): an integer, nothing else.
                    integer_start(&value)
                } else {
                    ATTRIBUTES.contains(&key.as_str())
                        || key.starts_with("data-blyg-")
                        || key == "data-line"
                };
                if !keep {
                    el.remove_attribute(&name);
                }
            }
            Ok(())
        }));
    // The rewriter fails only on its memory limits; then nothing of the
    // input is trusted.
    match rewrite_str(&marked, settings) {
        Ok(out) => match &formulas {
            Some(f) => f.fill(&out, false),
            None => out,
        },
        Err(_) => crate::util::escape_html(input),
    }
}

#[cfg(test)]
#[path = "sanitize_tests.rs"]
mod sanitize_tests;

#[cfg(test)]
mod tests {
    use super::sanitize_html;

    #[test]
    fn allowlist() {
        assert_eq!(
            sanitize_html("<p onclick=\"x()\" class=c>a<script>alert(1)</script>b</p>"),
            "<p class=c>ab</p>"
        );
        assert_eq!(
            sanitize_html("<ol start=\"3\">\n<li>a</li></ol><button>b</button>"),
            "<ol start=\"3\">\n<li>a</li></ol>b"
        );
        assert_eq!(
            sanitize_html("<a href=\"java&#x09;script:x\">j</a><a href=\"tel:1\">t</a>"),
            "<a>j</a><a href=\"tel:1\">t</a>"
        );
        assert_eq!(
            sanitize_html("<img src=\"data:image/png;base64,AA\" alt=\"\" loading=\"lazy\">"),
            "<img alt=\"\">"
        );
        assert_eq!(
            sanitize_html(
                "<blockquote class=\"blyg-transclusion\" data-blyg-id=\"x\" data-ytid=\"y\" data-line=\"2\">q</blockquote>"
            ),
            "<blockquote class=\"blyg-transclusion\" data-blyg-id=\"x\" data-line=\"2\">q</blockquote>"
        );
    }

    #[test]
    fn math_is_redrawn_or_dropped() {
        // No annotation: dropped, as before.
        assert_eq!(
            sanitize_html("<p>a<math><mi onclick=\"x()\">x</mi></math>b</p>"),
            "<p>ab</p>"
        );
        let out = sanitize_html(
            "<blockquote><p>a <math><semantics><mi>x</mi><annotation encoding=\"application/x-tex\">x&lt;/annotation&gt;&lt;script&gt;</annotation></semantics><script>alert(1)</script></math></p></blockquote>",
        );
        assert!(out.starts_with("<blockquote><p>a "), "{out}");
        assert!(!out.contains("<script"), "{out}");
        assert!(
            crate::math::allowed_math(
                &out[out.find("<math").unwrap()..out.find("</math>").unwrap() + 7]
            ),
            "{out}"
        );
        assert!(out.contains("&lt;script&gt;"), "{out}");
    }
}
