//! `blygger://` links (HIG plan 04:T3): another app, a bookmarklet or a
//! Shortcut hands Burrow a URL, and Burrow opens a panel for it.
//!
//! | URL | Opens |
//! |---|---|
//! | `blygger://capture?text=…&url=…&title=…` | quick capture, holding the text as a quote (and where it's from) |
//! | `blygger://new` | a new post |
//! | `blygger://open/<item>` | your post with that id |
//! | `blygger://reading` | Reading |
//!
//! A route only opens a panel: nothing here saves, publishes or sends,
//! and only what the user does in the panel does (HIG 04 O2,
//! `hig_deep_links_tests.rs`, which also holds [`parse`] to its law over
//! hostile URLs). A link is someone else's text: [`parse`] returns a
//! [`Route`] or refuses, never panics, cleans what it keeps (no control or
//! invisible characters, an address only if it is a plain web address) and
//! writes it back with [`to_url`] to the same route.
//!
//! The capture panel keeps its text when it loses focus, as it does after
//! "Capture in Burrow" in the Services menu: following a capture link is
//! the same choice as choosing that Service (a browser asks before it hands
//! a `blygger:` link to Burrow).
//!
//! The ways URLs arrive: macOS's `application:openURLs:` ([`listen`], the
//! one `on_open_urls` handler; `CFBundleURLTypes` in
//! `packaging/Info.plist.in`), and the command line, where Windows (and
//! `open -a`) put them ([`in_args`]).

use gpui_kit::*;

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Quick capture, holding `text` as a quote from `url` (titled `title`).
    Capture {
        text: String,
        url: Option<String>,
        title: Option<String>,
    },
    /// A new post.
    New,
    /// Your post, by its id on the blyg.
    Open(String),
    /// The reading screen.
    Reading,
}

const SCHEME: &str = "blygger:";

/// The route `url` names, or `None` (not ours, not a route, or holding
/// something a route can't).
pub fn parse(url: &str) -> Option<Route> {
    let rest = url.trim();
    let head = rest.get(..SCHEME.len())?;
    if !head.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let rest = &rest[SCHEME.len()..];
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    // A fragment says nothing to a route.
    let rest = rest.split('#').next().unwrap_or("");
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_end_matches('/');
    let (name, tail) = path.split_once('/').unwrap_or((path, ""));
    match name.to_ascii_lowercase().as_str() {
        "capture" if tail.is_empty() => {
            let (mut text, mut url, mut title) = (None, None, None);
            for pair in query.split('&') {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                let slot = match k {
                    "text" => &mut text,
                    "url" => &mut url,
                    "title" => &mut title,
                    _ => continue,
                };
                if slot.is_none() {
                    *slot = Some(decode(v)?);
                }
            }
            Some(Route::Capture {
                text: clean_text(&text.unwrap_or_default()),
                url: url.as_deref().and_then(web_address),
                title: title.as_deref().and_then(clean_title),
            })
        }
        "new" if tail.is_empty() => Some(Route::New),
        "reading" if tail.is_empty() => Some(Route::Reading),
        "open" => item_id(&decode(tail)?).map(Route::Open),
        _ => None,
    }
}

/// The link for `route`: [`parse`] reads it back as `route` (the tests
/// hold the two to each other; nothing in the app writes a link yet).
#[cfg(test)]
pub fn to_url(route: &Route) -> String {
    match route {
        Route::New => "blygger://new".into(),
        Route::Reading => "blygger://reading".into(),
        Route::Open(id) => format!("blygger://open/{}", encode(id)),
        Route::Capture { text, url, title } => {
            let mut q = vec![format!("text={}", encode(text))];
            if let Some(u) = url {
                q.push(format!("url={}", encode(u)));
            }
            if let Some(t) = title {
                q.push(format!("title={}", encode(t)));
            }
            format!("blygger://capture?{}", q.join("&"))
        }
    }
}

/// The `blygger:` URLs on a command line, with a stray quote or space a
/// badly quoted registration leaves around one trimmed off.
pub fn in_args(args: &[String]) -> Vec<String> {
    args.iter()
        .map(|a| a.trim_matches(|c: char| c == '"' || c == '\'' || c.is_whitespace()))
        .filter(|a| {
            a.get(..SCHEME.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(SCHEME))
        })
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// Percent-decoding (and `+` as a space, as a form encodes it); `None` for
/// a broken escape or bytes that aren't UTF-8.
fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let hex = s.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Characters a reader can't see that reorder or hide text (bidi controls,
/// zero-width characters).
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// The text to quote: line breaks and tabs kept (a `\r\n` or lone `\r`
/// becomes `\n`), every other control or invisible character dropped.
fn clean_text(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| (*c == '\n' || *c == '\t' || !c.is_control()) && !invisible(*c))
        .collect()
}

/// A title: one line, nothing invisible, at most 300 characters; `None`
/// for nothing.
fn clean_title(s: &str) -> Option<String> {
    let t: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !invisible(*c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(300)
        .collect();
    let t = t.trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// A plain web address, or `None`: http(s), and only printable ASCII that
/// can't end a Markdown link early (`capture_service::service_quote`'s rule).
fn web_address(s: &str) -> Option<String> {
    let u = s.trim();
    let lower = u.to_ascii_lowercase();
    ((lower.starts_with("https://") || lower.starts_with("http://"))
        && u.chars()
            .all(|c| matches!(c, '!'..='~') && !matches!(c, '<' | '>' | '`' | '\\')))
    .then(|| u.to_string())
}

/// An item id as the studio allows one (1 to 256 characters, no space,
/// control character or `/`), and not `.` or `..`.
fn item_id(s: &str) -> Option<String> {
    let n = s.chars().count();
    let ok = (1..=256).contains(&n)
        && !s
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '/' || invisible(c))
        && s != "."
        && s != "..";
    ok.then(|| s.to_string())
}

/// What a capture link puts in the panel: the text as a quote, with where
/// it's from; or, with no text, a link to the page.
pub fn capture_text(text: &str, url: Option<&str>, title: Option<&str>) -> Option<String> {
    if !text.trim().is_empty() {
        return crate::capture_service::service_quote(text, url);
    }
    let url = url?;
    let label = title.unwrap_or(url);
    Some(crate::app::notes::link(label, url))
}

/// The URLs on their way in: from `on_open_urls` (which has no `App` to
/// hand them to) and the command line, routed once the app runs.
pub struct Incoming(async_channel::Receiver<Vec<String>>);

/// Register the one `on_open_urls` handler; `args` are the command line's
/// (Windows passes a link there). Call [`init`] inside `run` with what this
/// returns.
pub fn listen(app: &Application, args: &[String]) -> Incoming {
    let (tx, rx) = async_channel::unbounded::<Vec<String>>();
    let from_args = in_args(args);
    if !from_args.is_empty() {
        let _ = tx.try_send(from_args);
    }
    app.on_open_urls(move |urls| {
        // Each URL is a route or nothing (`crate::deeplink::parse` below).
        let _ = tx.try_send(urls);
    });
    Incoming(rx)
}

/// Route each URL as it arrives.
pub fn init(incoming: Incoming, cx: &mut App) {
    let rx = incoming.0;
    cx.spawn(async move |cx| {
        while let Ok(urls) = rx.recv().await {
            for url in urls {
                match crate::deeplink::parse(&url) {
                    Some(route) => cx.update(|cx| follow(route, cx)),
                    None => eprintln!("blygger: not a link Burrow opens: {}", shown(&url)),
                }
            }
        }
    })
    .detach();
}

/// A URL for a log line: one line, not too long.
fn shown(url: &str) -> String {
    url.chars().filter(|c| !c.is_control()).take(120).collect()
}

/// Open what `route` names: the capture panel, or the main window (opened
/// again if it was closed) showing it.
pub fn follow(route: Route, cx: &mut App) {
    if let Route::Capture { text, url, title } = &route {
        match capture_text(text, url.as_deref(), title.as_deref()) {
            Some(q) => crate::capture::open_with(&q, cx),
            None => crate::capture::toggle(cx),
        }
        return;
    }
    let main = crate::capture::main_window(cx).filter(|h| h.update(cx, |_, _, _| ()).is_ok());
    if let Some(h) = main {
        in_main(h, route, cx);
        return;
    }
    let Some(reopen) = cx
        .try_global::<crate::menu_bar::Reopen>()
        .map(|r| r.0.clone())
    else {
        return;
    };
    let opened = reopen(cx);
    cx.spawn(async move |cx| {
        opened.await;
        cx.update(|cx| {
            if let Some(h) = crate::capture::main_window(cx) {
                in_main(h, route, cx);
            }
        });
    })
    .detach();
}

fn in_main(h: WindowHandle<crate::app::MainView>, route: Route, cx: &mut App) {
    cx.activate(true);
    let _ = h.update(cx, |view, window, cx| {
        crate::platform::deminiaturize(window);
        window.activate_window();
        view.follow_route(route, window, cx);
    });
}
