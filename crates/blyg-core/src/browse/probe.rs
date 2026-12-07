//! --- browse --- Telling which links name a blyg item without the blyg's
//! help: a port of blygger-studio 0.49's `src/peek.ts` (`classifyLinks`) for
//! a node that doesn't serve `POST /api/peek/links`.
//!
//! In the studio's order, for each distinct http(s) link (fragment dropped):
//!
//! 1. a permalink of our own blyg (`{origin}f/{id}/` or `t/{id}/`) is that
//!    item, with no request;
//! 2. a held post of a blyg subscription whose `page` is the link is that
//!    post, with no request;
//! 3. a cached answer younger than a week (hits and misses alike);
//! 4. otherwise the page is fetched with the token-less public client (its
//!    first 256 KiB, bounded in time), its first `<link rel="alternate"
//!    type="application/json" href=…>` (§5.8) is fetched, and the link names
//!    the item that document describes, when the document is a blyg item
//!    document (`blyg` key, string `id`, an http(s) `origin`) served from the
//!    origin it claims (§12.2). The answer is cached, except when the network
//!    failed (offline, a 5xx): that is asked again next time.
//!
//! One deliberate difference: the studio accepts a document from anywhere
//! under the claimed origin's parent path (for a root origin, any host); here
//! the document must come from the claimed origin's own scheme, host and
//! port.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::Value;

use super::{ItemRef, LinkTarget};
use crate::api::public::PublicClient;
use crate::backend::CoreError;
use crate::store::Store;

/// How long an answer is trusted (the studio's `PROBE_TTL_MS`).
pub const PROBE_TTL_MS: i64 = 7 * 24 * 3600 * 1000;
/// How much of a page is read for its `<link>` tags (`PAGE_BYTES`).
pub const PAGE_BYTES: u64 = 256 * 1024;
/// The largest item document read.
const DOC_BYTES: u64 = 2 * 1024 * 1024;
/// Pages probed at once (the studio's `mapLimit(urls, 4, …)`).
const PARALLEL: usize = 4;

/// The client for probes: short timeouts, and a ceiling on each request.
pub fn client() -> PublicClient {
    PublicClient::bounded(
        Duration::from_secs(5),
        Duration::from_secs(8),
        Duration::from_secs(12),
    )
}

/// `url` without its fragment, when it is an http(s) URL, folded the way a
/// URL from the network is before it meets a written origin (§12.2,
/// §15.4 step 2: lowercase scheme and host, no default port, uppercase
/// escapes), so [`own_permalink`]'s prefix test compares one spelling.
pub fn lookup_key(url: &str) -> Option<String> {
    crate::origin::fold_url(url)
}

/// The studio's item-id rule (`peek.ts` `ID_RE`).
fn valid_id(id: &str) -> bool {
    let n = id.chars().count();
    (1..=256).contains(&n)
        && !id
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '/')
}

/// `{origin}f/{id}` or `t/{id}`, with or without the trailing slash, for
/// one of `own` (normalized origins, ending in `/`).
pub fn own_permalink(key: &str, own: &[String]) -> Option<ItemRef> {
    for o in own {
        let Some(rest) = key.strip_prefix(o.as_str()) else {
            continue;
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let Some(id) = rest.strip_prefix("f/").or_else(|| rest.strip_prefix("t/")) else {
            continue;
        };
        if valid_id(id) && !id.contains(['?', '#']) {
            return Some(ItemRef {
                origin: o.clone(),
                id: id.to_string(),
            });
        }
    }
    None
}

/// One attribute's value from a single start tag, in each of HTML's three
/// forms: double-quoted, single-quoted, or unquoted. A minifier writes
/// `href=https://…` (Hugo's drops the quotes a value doesn't need, so a
/// minified page's `<link>` carries none at all: blygger-studio#181), and
/// §15.4 step 1's locating floor (protocol 0.4, twenty-sixth revision,
/// decision #124): a start tag's attributes are read in order, each a name
/// and optionally `=` and a value double-quoted, single-quoted or unquoted,
/// an unquoted value ending at whitespace or `>`. Text inside a quoted value
/// is never an attribute, so `title="… href=/x"` names no `href`. `name` is
/// ASCII lowercase and matches case-insensitively; the first attribute of
/// that name wins, as in HTML. No HTML parser is needed (§3). The studio's
/// `tagAttribute` (`src/html-attr.ts`).
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let b = tag.as_bytes();
    let stop = |c: u8| c.is_ascii_whitespace() || c == b'>';
    // Past `<` and the tag's own name.
    let mut i = 1;
    while i < b.len() && !stop(b[i]) && b[i] != b'/' {
        i += 1;
    }
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() || b[i] == b'>' {
            return None;
        }
        // A name: at least one character (HTML keeps a leading `=` in it).
        let start = i;
        i += 1;
        while i < b.len() && !stop(b[i]) && b[i] != b'/' && b[i] != b'=' {
            i += 1;
        }
        // All delimiters are ASCII, so every index here is a char boundary.
        let found = &tag[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            match b.get(i) {
                // Quoted: up to the closing quote. Without one, the rest of
                // the tag is inside the value, so no attribute follows.
                Some(&q @ (b'"' | b'\'')) => {
                    let from = i + 1;
                    let end = from + tag[from..].find(q as char)?;
                    i = end + 1;
                    &tag[from..end]
                }
                // Unquoted: up to whitespace or `>`, or to the end when
                // [`PAGE_BYTES`] cut the tag short.
                _ => {
                    let from = i;
                    while i < b.len() && !stop(b[i]) {
                        i += 1;
                    }
                    &tag[from..i]
                }
            }
        } else {
            ""
        };
        if found.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
}

/// §15.4 step 1: in `href`, `&amp;` and numeric character references
/// (`&#38;`, `&#038;`, `&#x26;`) are decoded, each once. Other named
/// references are outside the floor and stay as written. A numeric
/// reference to no character (zero, a surrogate, past U+10FFFF) is U+FFFD,
/// as HTML reads it.
fn decode_href(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("&amp;") {
            out.push('&');
            rest = after;
            continue;
        }
        if let Some((c, len)) = numeric_reference(rest) {
            out.push(c);
            rest = &rest[len..];
            continue;
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

/// `&#…;` or `&#x…;` at the start of `s`: the character and the reference's
/// length in bytes.
fn numeric_reference(s: &str) -> Option<(char, usize)> {
    let body = s.strip_prefix("&#")?;
    let (digits, radix, lead) = match body.as_bytes().first()? {
        b'x' | b'X' => (&body[1..], 16, 3),
        _ => (body, 10, 2),
    };
    let n = digits
        .bytes()
        .take_while(|c| (*c as char).is_digit(radix))
        .count();
    if n == 0 || digits.as_bytes().get(n) != Some(&b';') {
        return None;
    }
    // Too many digits is past U+10FFFF however it parses.
    let code = u32::from_str_radix(&digits[..n], radix).unwrap_or(u32::MAX);
    let c = char::from_u32(code)
        .filter(|c| *c != '\0')
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    Some((c, lead + n + 1))
}

/// §5.8: the first `<link rel="alternate" type="application/json" href>` in
/// the page's first [`PAGE_BYTES`], in document order, resolved against
/// `base` (the URL the page was served from). The studio's `alternateJsonHref`.
pub fn alternate_json_href(html: &str, base: &str) -> Option<String> {
    let mut end = html.len().min(PAGE_BYTES as usize);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    let head = &html[..end];
    let lower = head.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("<link") {
        let at = from + i;
        from = at + 5;
        // `<link` as a whole tag name.
        if !lower[from..].starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/') {
            continue;
        }
        let Some(close) = head[at..].find('>') else {
            break;
        };
        let tag = &head[at..at + close + 1];
        let rel = attr(tag, "rel").unwrap_or_default().to_ascii_lowercase();
        let ty = attr(tag, "type").unwrap_or_default().to_ascii_lowercase();
        // §15.4 step 1: `rel` is a space-separated token list, and `type` is
        // compared as a media type with its parameters set aside — so
        // `application/json; charset=utf-8` is the item document's type and
        // `application/json+oembed` (a CMS page lists one first) is not.
        let media = ty.split(';').next().unwrap_or_default().trim();
        if rel.split_ascii_whitespace().any(|r| r == "alternate") && media == "application/json" {
            let Some(href) = attr(tag, "href").filter(|h| !h.is_empty()) else {
                continue;
            };
            let base = url::Url::parse(base).ok()?;
            return base
                .join(&decode_href(href))
                .ok()
                .map(|u| u.to_string());
        }
    }
    None
}

/// The item a fetched document describes, when it is a blyg item document
/// served (`at`, after redirects) from the origin it claims.
pub fn item_of_doc(doc: &Value, at: &str) -> Option<ItemRef> {
    doc.get("blyg")?;
    let id = doc.get("id")?.as_str().filter(|i| valid_id(i))?;
    let origin = crate::profile::normalize_origin(doc.get("origin")?.as_str()?)?;
    let o = url::Url::parse(&origin).ok()?;
    let a = url::Url::parse(at).ok()?;
    let same = o.scheme() == a.scheme()
        && o.host_str() == a.host_str()
        && o.port_or_known_default() == a.port_or_known_default();
    same.then(|| ItemRef {
        origin,
        id: id.to_string(),
    })
}

/// What one probe learned: `Ok(answer)` is worth caching; `Err` is a
/// network failure, asked again next time.
fn probe(public: &PublicClient, url: &str) -> Result<Option<ItemRef>, ()> {
    let failed = |e: CoreError| match e {
        CoreError::Offline => Err(()),
        CoreError::Rejected { status, .. } if status >= 500 || status == 429 => Err(()),
        _ => Ok(None),
    };
    let (html, at) = match public.get_page(url, PAGE_BYTES) {
        Ok(p) => p,
        Err(e) => return failed(e),
    };
    let Some(href) = alternate_json_href(&html, &at) else {
        return Ok(None);
    };
    match public.get_json_at(&href, DOC_BYTES) {
        Ok((doc, at)) => Ok(item_of_doc(&doc, &at)),
        Err(e) => failed(e),
    }
}

/// Classify `urls` locally (see the module docs). Order follows `urls`; a
/// link that isn't http(s) is `None`.
pub fn classify(
    store: &Store,
    public: &PublicClient,
    own: &[String],
    urls: &[String],
    now: i64,
) -> Vec<LinkTarget> {
    let keys: Vec<Option<String>> = urls.iter().map(|u| lookup_key(u)).collect();
    let mut answers: std::collections::HashMap<String, Option<ItemRef>> = Default::default();
    let mut ask: Vec<String> = Vec::new();
    for k in keys.iter().flatten() {
        if answers.contains_key(k) || ask.contains(k) {
            continue;
        }
        let known = own_permalink(k, own)
            .map(Some)
            .or_else(|| store.held_item_at(k).map(Some))
            .or_else(|| store.cached_link_probe(k, now - PROBE_TTL_MS));
        match known {
            Some(a) => {
                answers.insert(k.clone(), a);
            }
            None => ask.push(k.clone()),
        }
    }
    if !ask.is_empty() {
        let next = AtomicUsize::new(0);
        let found: Vec<(String, Result<Option<ItemRef>, ()>)> = std::thread::scope(|s| {
            let workers: Vec<_> = (0..PARALLEL.min(ask.len()))
                .map(|_| {
                    s.spawn(|| {
                        let mut got = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(k) = ask.get(i) else { break };
                            got.push((k.clone(), probe(public, k)));
                        }
                        got
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_default())
                .collect()
        });
        for (k, r) in found {
            match r {
                Ok(a) => {
                    let _ = store.put_link_probe(&k, a.as_ref(), now);
                    answers.insert(k, a);
                }
                Err(()) => {
                    answers.insert(k, None);
                }
            }
        }
    }
    urls.iter()
        .zip(keys)
        .map(|(u, k)| LinkTarget {
            url: u.clone(),
            target: k.and_then(|k| answers.get(&k).cloned().flatten()),
        })
        .collect()
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
