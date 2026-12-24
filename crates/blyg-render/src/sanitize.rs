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
//!
//! One addition: `data-line`, the desktop preview's own source-line
//! attribute, is kept (the Worker's preview has none).

use lol_html::html_content::ContentType;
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

/// `sanitizeHtml`. A `math` element is never kept: each top-level formula
/// is redrawn from its TeX annotation, or dropped without one (`math.rs`).
pub(crate) fn sanitize_html(html: &str) -> String {
    let (marked, formulas) = crate::math::Formulas::collect(html);
    let math = formulas.as_ref();
    // workerd treats `<esi:include>` as an ordinary tag (no compat flag).
    let settings = RewriteStrSettings::new()
        .with_enable_esi_tags(false)
        .append_element_content_handler(element!("*", |el| {
            let tag = el.tag_name();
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
        Err(_) => crate::util::escape_html(html),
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
