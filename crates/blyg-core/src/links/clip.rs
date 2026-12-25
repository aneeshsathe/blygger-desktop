//! Link from Clipboard (blygger-studio 0.83 `src/ui/links.ts`, the
//! composer's "link from clipboard", `authoring.tsx:333-341`): a lone
//! http(s) URL, its tracking parameters removed, put in as
//! `[selection](url)`, or as the autolink `<url>` when nothing is selected.
//!
//! A port of the studio's pure helpers, rule for rule. A URL with no
//! trackers comes back exactly as given (trimmed): nothing re-serialised,
//! nothing re-encoded. One with trackers is re-serialised as the WHATWG
//! URL standard does it (the `url` crate, as the studio's `URL`), its page
//! parameters, their order and its fragment kept. Offsets are bytes of the
//! Rust string (the studio's are UTF-16 units).
//!
//! No page titles are fetched: with nothing selected the link goes in as
//! an autolink, as in the studio.

use blyg_render::is_js_ws;

/// The studio's `TRACKERS`: query parameters that only track the click,
/// never select the page (case ignored).
const TRACKERS: &[&str] = &[
    "fbclid", "gclid", "dclid", "msclkid", "mc_cid", "mc_eid", "igshid", "si", "ref_src", "ref",
    "_hsenc", "_hsmi", "mkt_tok",
];

/// Whether query parameter `key` is a tracker: `utm_` and a word, or one
/// of [`TRACKERS`], in any case (`/^(utm_\w+|…)$/i`).
pub fn is_tracker(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("utm_") {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    }
    TRACKERS.contains(&lower.as_str())
}

/// JavaScript's `trim()`.
fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

/// The studio's `isUrl`: a lone http(s) URL and nothing else (whitespace
/// around it allowed), `/^https?:\/\/\S+$/i`.
pub fn is_url(text: &str) -> bool {
    let t = js_trim(text);
    let head = |scheme: &str| {
        t.as_bytes()
            .get(..scheme.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(scheme.as_bytes()))
    };
    let rest = if head("https://") {
        &t[8..]
    } else if head("http://") {
        &t[7..]
    } else {
        return false;
    };
    !rest.is_empty() && !rest.chars().any(is_js_ws)
}

/// A URL with its trackers removed, and how many went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    pub url: String,
    /// Occurrences removed: a key given twice counts twice.
    pub removed: usize,
}

/// The studio's `cleanUrl`: `raw` with its tracking parameters removed.
/// `None` when it isn't an http(s) URL, or doesn't parse as one.
pub fn clean_url(raw: &str) -> Option<Cleaned> {
    let text = js_trim(raw);
    if !is_url(text) {
        return None;
    }
    let mut url = url::Url::parse(text).ok()?;
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let removed = pairs.iter().filter(|(k, _)| is_tracker(k)).count();
    if removed == 0 {
        return Some(Cleaned {
            url: text.to_string(),
            removed: 0,
        });
    }
    let kept: Vec<(String, String)> = pairs.into_iter().filter(|(k, _)| !is_tracker(k)).collect();
    if kept.is_empty() {
        // URLSearchParams' update: an empty query is no query at all.
        url.set_query(None);
    } else {
        url.query_pairs_mut().clear().extend_pairs(kept);
    }
    Some(Cleaned {
        url: url.to_string(),
        removed,
    })
}

/// A URL made safe as a markdown link destination: `(`, `)`, `<`, `>` and
/// whitespace percent-encoded (the studio's `destination`).
fn destination(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        if matches!(c, '(' | ')' | '<' | '>') || is_js_ws(c) {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// Link text with its brackets and backslashes escaped, so a `]` can't end
/// the link early (the studio's `label`).
fn label(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The studio's `linkMarkdown`: `[selection](url)`, or the autolink
/// `<url>` when nothing is selected.
pub fn link_markdown(url: &str, selection: &str) -> String {
    if selection.is_empty() {
        format!("<{}>", destination(url))
    } else {
        format!("[{}]({})", label(selection), destination(url))
    }
}

/// What [`insert_link`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inserted {
    pub text: String,
    /// Just after the link.
    pub caret: usize,
    /// Trackers removed.
    pub removed: usize,
    /// The selection became the link's text (else an autolink went in).
    pub linked: bool,
}

/// The studio's `insertLink`: a link for `raw` over `start..end` of `text`
/// (bytes): the selected words become its text, or with nothing selected
/// an autolink goes in at the caret. `None` when `raw` isn't an http(s)
/// URL, or the range isn't one of `text`.
pub fn insert_link(text: &str, start: usize, end: usize, raw: &str) -> Option<Inserted> {
    let clean = clean_url(raw)?;
    let selection = text.get(start..end)?;
    let link = link_markdown(&clean.url, selection);
    let before = &text[..start];
    Some(Inserted {
        text: format!("{before}{link}{}", &text[end..]),
        caret: before.len() + link.len(),
        removed: clean.removed,
        linked: !selection.is_empty(),
    })
}

/// The studio's `linkToast`: what went in, and how many trackers went.
pub fn link_toast(removed: usize, linked: bool) -> String {
    let what = if linked {
        "linked selection"
    } else {
        "inserted link"
    };
    match removed {
        0 => what.to_string(),
        1 => format!("{what} · 1 tracker removed"),
        n => format!("{what} · {n} trackers removed"),
    }
}
