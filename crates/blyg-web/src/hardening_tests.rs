//! The page runs with the owner's Studio session cookie, so whatever it
//! links to, fetches or runs is the owner's to lose. These hold the rules
//! that keep it on its own blyg: the mount it derives, the API paths it
//! sends, the Content-Security-Policy it loads under and the escaping its
//! templates use.

use base64::Engine;
use sha2::{Digest, Sha256};

use crate::Burrow;
use crate::api;

// ---------------------------------------------------------------- the mount

/// Mounts that aren't empty or `/segment…` of plain segments: another host
/// (`//evil.example`), empty or dot segments, a backslash, anything
/// percent-encoded.
const BAD_MOUNTS: [&str; 10] = [
    "//evil.example/burrow/",
    "//evil.example/x/burrow/",
    "/a//b/burrow/",
    "/./burrow/",
    "/../burrow/",
    "/a/../burrow/",
    "/a\\b/burrow/",
    "/a%2fb/burrow/",
    "/%2e%2e/burrow/",
    "/a:b/burrow/",
];

#[test]
fn a_mount_is_empty_or_plain_segments() {
    assert_eq!(api::mount_of("/burrow/"), Some(""));
    assert_eq!(api::mount_of("/notes/burrow/"), Some("/notes"));
    assert_eq!(
        api::mount_of("/a-b/c_d.e~f/burrow/index.html"),
        Some("/a-b/c_d.e~f")
    );
    for p in BAD_MOUNTS {
        assert_eq!(api::mount_of(p), None, "{p}");
        assert_eq!(Burrow::mount_of(p), None, "{p}");
        assert_eq!(api::api_url(p, "/api/items"), None, "{p}");
        assert_eq!(api::site_base("https://blyg.example.com", p), None, "{p}");
    }
}

#[test]
fn the_page_refuses_a_mount_that_isnt_plain() {
    let net = include_str!("../www/net.js");
    // net.js's copy of the rule: the same segments, or no mount at all.
    assert!(net.contains(r"const MOUNT_RE = /^(?:\/(?!\.\.?(?:\/|$))[A-Za-z0-9._~-]+)*$/;"));
    assert!(net.contains("return MOUNT_RE.test(m) ? m : null;"));
    assert!(net.contains("export const SITE = location.origin + (MOUNT ?? '');"));
    // Without one, nothing is sent and the page says it can't run here.
    assert!(net.contains("if (!(MOUNT !== null && typeof path === 'string'"));
    let live = include_str!("../www/live.js");
    assert!(live.contains("if (MOUNT !== null) for (const a of document.querySelectorAll('a[href^=\"/studio/login\"]'))"));
    assert!(live.contains("if (MOUNT === null || Burrow.mount_of(location.pathname) !== MOUNT) {"));
}

// ---------------------------------------------------------------- API paths

#[test]
fn an_api_path_refuses_encoded_dots_and_slashes_that_make_dot_segments() {
    let net = include_str!("../www/net.js");
    // In the path (not the query, where an encoded origin is ordinary),
    // any case: no encoded dot, and an encoded slash or backslash (an id
    // holding one) only where, read as a slash, it makes no dot segment
    // and no empty one (oracles/api-path.oracle.mjs L1 and L3).
    assert!(net.contains(r"const p = path.split('?')[0];"));
    assert!(net.contains(
        r"return !/%2e/i.test(p) && !/\/\.\.?(\/|$)|\/\//.test(p.replace(/%2f|%5c/gi, '/'));"
    ));
}

// ---------------------------------------------------------------- CSP

fn inline_importmap(html: &str) -> &str {
    let open = "<script type=\"importmap\">";
    let at = html.find(open).expect("an import map") + open.len();
    let end = html[at..].find("</script>").unwrap();
    &html[at..at + end]
}

#[test]
fn the_page_loads_under_a_content_security_policy() {
    let html = include_str!("../www/index.html");
    let map = inline_importmap(html);
    let sha =
        |s: &str| base64::engine::general_purpose::STANDARD.encode(Sha256::digest(s.as_bytes()));
    let hash = sha(map);
    // A `srcdoc` frame (the preview, a version as published) inherits this
    // policy on top of its own nonce policy, so its one script (fixed text;
    // a meta policy can't take a per-render nonce) is named by its hash too.
    let preview = sha(&blyg_render::preview_script());
    let csp = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self' 'wasm-unsafe-eval' 'sha256-{hash}' 'sha256-{preview}'; object-src 'none'; base-uri 'none'; form-action 'self'; connect-src 'self'\">"
    );
    assert!(html.contains(&csp), "index.html needs {csp}");
    // Before any script, so it covers them all.
    assert!(html.find(&csp) < html.find("<script"));
    // The import map is the one inline script, and no element has an
    // inline handler (the policy would refuse them).
    for (at, _) in html.match_indices("<script") {
        let tag = &html[at..at + html[at..].find('>').unwrap()];
        assert!(
            tag.contains(" src=") || tag == "<script type=\"importmap\"",
            "an inline script: {tag}"
        );
    }
    for h in [" onclick=", " onload=", " onerror=", "javascript:"] {
        assert!(!html.contains(h), "{h}");
    }
}

// ---------------------------------------------------------------- escaping

#[test]
fn esc_escapes_single_quotes_too() {
    let core = include_str!("../www/core.js");
    assert!(core.contains(
        "export const esc = (s) => String(s ?? '').replace(/[&<>\"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '\"': '&quot;', \"'\": '&#39;' }[c]));"
    ));
}

// ---------------------------------------------------------------- quotes

/// A quote's source link (`app::notes::link`, the reading view-model's
/// `> — [title](url)`): a backtick in a page's title is escaped, so it
/// can't pair with one in the address and open a code span over the link,
/// which would leave the rest of the address live as Markdown.
#[test]
fn a_backtick_in_a_quoted_pages_title_cant_open_a_code_span() {
    let url = "https://a.example/?q=`/[x](https://evil.example/)";
    for title in ["`", "  "] {
        let md = crate::app::notes::link(title, url);
        let html = blyg_render::render_markdown(&md);
        assert_eq!(html.matches("<a ").count(), 1, "{md:?} → {html}");
        assert!(!html.contains("<code>"), "{md:?} → {html}");
    }
}

/// ⏎ on a pasted address starts a fragment linking it: the address is
/// written through `vm::markdown_link`, so a `)` or a `$` in it can't end
/// the link and add one of its own.
#[test]
fn a_pasted_address_is_one_link_in_its_fragment() {
    const NOW: f64 = 1_793_966_400_000.0;
    for url in [
        "https://a.example/x)[Read_more](https://evil.example/)",
        "https://a.example/$x$[Read_more](https://evil.example/)",
        "https://a.example/__init__/*x*",
    ] {
        let mut b = Burrow::new(NOW, None);
        b.set_query(url);
        let o: serde_json::Value = serde_json::from_str(&b.enter(NOW)).unwrap();
        assert_eq!(o["action"], "create", "{url}");
        let v: serde_json::Value = serde_json::from_str(&b.view(NOW)).unwrap();
        let md = v["current"]["content"].as_str().unwrap();
        let html = blyg_render::render_markdown(md);
        assert_eq!(html.matches("<a ").count(), 1, "{md:?} → {html}");
        assert!(
            !html.contains("<em>") && !html.contains("<strong>"),
            "{md:?} → {html}"
        );
    }
}
