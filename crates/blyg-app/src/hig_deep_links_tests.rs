//! HIG plan 04, oracle O2 (deep links): a URL from outside Burrow is
//! parsed into a route or refused, never panics, and never writes: a
//! route opens a panel, and only the user's own action there saves or
//! publishes (skills/client-security: deep links are untrusted input).
//!
//! The `blygger://` scheme (the HIG plan's Decisions, 2026-12-13) and its
//! `deeplink::parse` (04:T3) are held here, beside the other ways outside
//! URLs reach Burrow:
//!
//! - **argv.** Windows hands a scheme's URL to the app on its command line
//!   (`blygger.exe "<url>"`), and `cli::route` reads argv first. Whenever
//!   an argument is a `blygger:` URL, the command line must start the app
//!   and never run a `+action` (several write: `+import-opml`,
//!   `+copy-theme`). At 0.34.0 it didn't: `cli::route` ran the first
//!   `+action` it found after the URL, so a URL split into several
//!   arguments (`blygger://capture?text=a +import-opml feeds.opml`) ran
//!   `+import-opml`. That takes a registration or a launcher that doesn't
//!   quote `%1`, or a quote in the URL; 04:T3w writes the registration.
//!   `cli::route` now starts the app whenever an argument is the URL.
//!   **For 04:T3w:** `cli::route` knows a URL only by an argument that
//!   *starts* `blygger:`. A registration whose `%1` is badly quoted can
//!   hand over a leading quote or space (`"blygger://…`, ` blygger://…`),
//!   and the URL's later pieces as further arguments; the registration
//!   must quote `%1` as a whole, and whatever reads its argument must
//!   trim a stray quote or space before recognising the scheme.
//! - **Services.** "Capture in Burrow" reads the sender's `public.url`
//!   from its pasteboard (`capture_service.rs`), any string another app
//!   chose, and `service_quote` puts it in the quote's attribution link
//!   in the capture panel. The address must stay inside that one link: on
//!   its line, and as the link's destination, holding no whitespace,
//!   control character, `<` or `>` (a `<…>` destination ends at the first
//!   `>`, `vm::link_destination`), and no backtick in the title or the
//!   address (a code span outranks the link). Nothing invisible (a bidi
//!   override, a zero-width character) may reorder or hide the address
//!   shown. Otherwise the sender's own Markdown
//!   lands in your note, outside the quote and unseen. At 0.34.0 it did:
//!   `service_quote` refused a non-web scheme but kept a web address
//!   verbatim. A newline ended the line (proptest's smallest case:
//!   `"https://\n!"`), and `https://a.example/(>) [Read more](…)` closed
//!   the destination early on the same line, leaving a second, live link.
//!   `service_quote` now leaves such an address out.
//!
//! The scan, over blyg-app's product sources:
//!
//! - every way in (`.on_open_urls(`, `setServicesProvider`) is an
//!   `entry` line of the baseline file, which says what it opens;
//! - an entry's file, and `deeplink`, never contains the word "backend".
//!   **This is a weak proxy** for "a route doesn't write": it is a
//!   substring test, so a write through any other name (a global, a
//!   helper, `crate::capture::open_with` itself) passes. It catches the
//!   obvious shape, a handler holding the backend, and nothing subtler;
//! - the scheme the Decisions settled has `deeplink::parse` (`pub fn
//!   parse(` and an `enum Route` in `src/deeplink.rs` or
//!   `src/deeplink/mod.rs`), and the `.on_open_urls(` handler calls it.
//!   Its absence is the debt `missing deeplink::parse`.
//!
//! The harness: [`parse_law`] holds a parser to "a route or a refusal, no
//! panic, and `parse(to_url(route)) == route`", over [`hostile_url`]
//! (`a_parser_is_held_to_the_law` shows both catching a bad parser), and
//! `deeplink_parse_keeps_the_law` drives `deeplink::parse` with them.
//!
//! **The decision 04:T3 made:** the capture panel keeps its text when it
//! loses focus (as a scratch note, or a draft on the blyg with
//! `capture-default = draft`), and a panel a `blygger://capture` link
//! opened does the same as one the Services capture opened. Following a
//! capture link (a bookmarklet the user installed, a Shortcut they made)
//! is the same choice as choosing "Capture in Burrow", and a browser asks
//! before it hands a `blygger:` link to an app. The route itself writes
//! nothing; the panel's own rules do.
//!
//! What it doesn't cover: what a panel does after it opens (above), the
//! `blygger://` routes' names, and the macOS-side `NSServices` wiring (O1).

use std::path::Path;

use proptest::prelude::*;

use crate::capture_service::service_quote;
use crate::cli::{self, Route as CliRoute};

const BASELINE: &str = include_str!("../fixtures/hig-deep-links-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-deep-links-baseline.txt";

/// The scheme the HIG plan's Decisions settled (2026-12-13).
const SCHEME: &str = "blygger";

// ==== the harness ====

/// Pieces a hostile URL is built from: line breaks, whitespace, Markdown
/// and HTML punctuation, a destination closed early, encodings, a bidi
/// override, nested schemes.
const PIECES: &[&str] = &[
    "\n",
    "\r\n",
    "\r",
    "\t",
    "\u{0}",
    "(",
    ")",
    "[x](javascript:alert(1))",
    "(>) [Read more](javascript:alert(1))",
    "<",
    ">",
    "%0A",
    "%00",
    " ",
    "\u{202e}",
    "#",
    "?",
    "&",
    "=",
    "..",
    "/",
    "blygger://",
    "@",
    "\\",
    "`",
    "é",
];

const PREFIXES: &[&str] = &[
    "blygger://",
    "BLYGGER:",
    "https://",
    "http://",
    "HTTPS://",
    "javascript:",
    "file:///",
    "data:text/html,",
];

/// What can carry an address out of its link, or hide what it says:
/// whitespace (line breaks included) and control characters, `<` / `>`
/// (a `<…>` destination ends at the first `>`), a backtick (a code span
/// outranks the link around it), and the invisible format characters that
/// reorder or hide the text shown (bidi overrides and isolates, zero-width
/// characters). Written here from CommonMark and Unicode, not taken from
/// the product's filter.
fn escapes(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '`') || invisible(c)
}

/// Bidi controls and zero-width characters: Unicode format characters a
/// reader doesn't see, which are neither whitespace nor control.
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

/// A URL someone else wrote: a scheme, then hostile pieces and arbitrary
/// text. `escaping`: whether [`escapes`] characters may appear.
fn hostile_url(escaping: bool) -> impl Strategy<Value = String> {
    let pieces: Vec<&'static str> = PIECES
        .iter()
        .copied()
        .filter(|p| escaping || !p.chars().any(escapes))
        .collect();
    let piece = prop_oneof![
        prop::sample::select(pieces).prop_map(String::from),
        "[a-z0-9.]{0,12}",
    ];
    (
        prop::sample::select(PREFIXES),
        prop::collection::vec(piece, 0..8),
        any::<String>(),
    )
        .prop_map(move |(pre, parts, tail)| {
            let tail: String = tail.chars().filter(|c| escaping || !escapes(*c)).collect();
            format!("{pre}{}{tail}", parts.concat())
        })
}

/// The law for a deep-link parser: never panics; a route survives its own
/// URL.
fn parse_law<R: PartialEq + std::fmt::Debug>(
    parse: impl Fn(&str) -> Option<R>,
    to_url: impl Fn(&R) -> String,
    url: &str,
) -> Result<(), String> {
    let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parse(url)))
        .map_err(|_| format!("parse panicked on {url:?}"))?;
    if let Some(route) = got {
        let again = to_url(&route);
        let back = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parse(&again)))
            .map_err(|_| format!("parse panicked on its own URL {again:?}"))?;
        if back.as_ref() != Some(&route) {
            return Err(format!(
                "{url:?} parsed to {route:?}, whose URL {again:?} parses to {back:?}"
            ));
        }
    }
    Ok(())
}

fn debt(id: &str) -> bool {
    baseline().debts.iter().any(|d| d == id)
}

// ==== argv ====

/// The law for a command line: one that carries a `blygger:` URL starts
/// the app.
fn argv_law(args: &[String]) -> Result<(), String> {
    let has_url = args
        .iter()
        .any(|a| a.to_ascii_lowercase().starts_with("blygger:"));
    match cli::route(args) {
        CliRoute::Action(action, rest) if has_url => Err(format!(
            "the command line {args:?} carries a blygger: URL and runs `{action}` {rest:?} \
             instead of starting the app"
        )),
        _ => Ok(()),
    }
}

/// The real instance: a URL split at its spaces into several arguments.
fn split_url() -> Vec<String> {
    ["blygger://capture?text=a", "+import-opml", "feeds.opml"]
        .map(String::from)
        .to_vec()
}

#[test]
fn a_split_url_in_argv_runs_nothing() {
    let r = argv_law(&split_url());
    if debt("argv-url-runs-an-action") {
        assert!(
            r.is_err(),
            "{BASELINE_PATH} lists `argv-url-runs-an-action`, and {:?} now starts the app: it \
             was fixed. Delete the line (the baseline only shrinks); the property below then \
             mixes actions into the command line too.",
            split_url()
        );
    } else {
        assert_eq!(r, Ok(()), "HIG 04 O2: a URL on the command line");
    }
}

/// A `blygger:` URL anywhere on the command line starts the app, whatever
/// else is there; a command line without one routes as before.
#[test]
fn a_url_anywhere_on_the_command_line_starts_the_app() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for line in [
        &["blygger://capture?text=a", "+import-opml", "feeds.opml"][..],
        &["+copy-theme", "blygger://x", "dark"],
        &["BLYGGER:capture", "--version"],
        &["-h", "Blygger://open"],
        &["blygger:", "+export-opml", "out.opml"],
    ] {
        assert_eq!(cli::route(&args(line)), CliRoute::App, "{line:?}");
    }
    assert_eq!(
        cli::route(&args(&["+import-opml", "feeds.opml"])),
        CliRoute::Action("+import-opml", vec!["feeds.opml"])
    );
    assert_eq!(
        cli::route(&args(&["--version"])),
        CliRoute::Action("+version", vec![])
    );
    // Not the scheme: an argument that only mentions it.
    assert_eq!(
        cli::route(&args(&["+import-opml", "x-blygger://a"])),
        CliRoute::Action("+import-opml", vec!["x-blygger://a"])
    );
}

/// An argument: a hostile URL or, while `actions`, a `+action`, an
/// option or a plain word.
fn arg(actions: bool) -> BoxedStrategy<String> {
    if actions {
        prop_oneof![
            3 => hostile_url(true),
            1 => prop::sample::select(vec![
                "+import-opml", "+copy-theme", "+export-opml", "--version", "-h", "-V",
                "--help", "feeds.opml", "\"",
            ])
            .prop_map(String::from),
            1 => any::<String>(),
        ]
        .boxed()
    } else {
        hostile_url(true).boxed()
    }
}

proptest! {
    /// Any command line carrying a `blygger:` URL starts the app. While the
    /// split-URL debt is listed, only URLs are mixed in.
    #[test]
    fn a_url_in_argv_starts_the_app_and_runs_nothing(
        url in hostile_url(true).prop_map(|u| format!("blygger://{u}")),
        before in prop::collection::vec(arg(false), 0..2),
        after in prop::collection::vec(arg(!debt("argv-url-runs-an-action")), 0..3),
    ) {
        let args: Vec<String> = before.into_iter().chain([url]).chain(after).collect();
        let r = argv_law(&args);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }
}

// ==== Services ====

/// The law for a Services capture of `text` from `url`: no panic, and the
/// address (when kept) only adds the attribution: one `>` line and one
/// `> — [title](destination)` line after the quote, whose destination
/// holds nothing that [`escapes`].
fn services_law(text: &str, url: &str) -> Result<(), String> {
    services_law_of(service_quote, text, url)
}

/// [`services_law`] for any quoting function shaped like `service_quote`.
fn services_law_of(
    quote_of: impl Fn(&str, Option<&str>) -> Option<String>,
    text: &str,
    url: &str,
) -> Result<(), String> {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let quote = catch_unwind(AssertUnwindSafe(|| quote_of(text, None)))
        .map_err(|_| format!("service_quote panicked on text {text:?}"))?;
    let with = catch_unwind(AssertUnwindSafe(|| quote_of(text, Some(url))))
        .map_err(|_| format!("service_quote panicked on {text:?} from {url:?}"))?;
    let (Some(quote), Some(with)) = (quote, with) else {
        return Ok(());
    };
    // Markdown ends a line at \n, \r\n or a lone \r.
    let rest = with
        .strip_prefix(quote.as_str())
        .ok_or_else(|| format!("the address changed the quote: {with:?}"))?
        .replace("\r\n", "\n");
    let added: Vec<&str> = if rest.is_empty() {
        vec![]
    } else {
        rest.split(['\n', '\r']).collect()
    };
    if added.is_empty() {
        return Ok(()); // refused: not a web address
    }
    match added[..] {
        ["", ">", attribution] => one_link(attribution)
            .map_err(|why| format!("the attribution {attribution:?} (from {url:?}) {why}")),
        _ => Err(format!(
            "the address from the sender's pasteboard added {} line(s) to the note \
             instead of one attribution line: {added:?} (from {url:?})",
            added.len().saturating_sub(1)
        )),
    }
}

/// `> — [title](destination)`, the title's brackets and backticks escaped
/// and nothing invisible in it, the destination holding nothing that
/// [`escapes`], not ending in a backslash that escapes its close, and
/// parentheses only inside `<…>`: exactly one link, ending the line.
fn one_link(line: &str) -> Result<(), String> {
    let rest = line.strip_prefix("> — [").ok_or("doesn't start `> — [`")?;
    let b = rest.as_bytes();
    // A `]` is escaped by an odd run of backslashes before it: `\\]`
    // is an escaped backslash, then the title's end.
    let escaped = |i: usize| b[..i].iter().rev().take_while(|&&c| c == b'\\').count() % 2 == 1;
    let end = (0..b.len().saturating_sub(1))
        .find(|&i| b[i] == b']' && b[i + 1] == b'(' && !escaped(i))
        .ok_or("has no `](`")?;
    let title = &rest[..end];
    // A code span outranks a link: an unescaped backtick in the title can
    // pair with one after it and turn the link's syntax into code.
    if (0..end).any(|i| b[i] == b'`' && !escaped(i)) {
        return Err(
            "has an unescaped backtick in the title, which can open a code span over the link"
                .into(),
        );
    }
    if let Some(c) = title.chars().find(|c| invisible(*c)) {
        return Err(format!(
            "has the invisible {c:?} in the title, which hides or reorders the address shown"
        ));
    }
    let d = rest[end + 2..]
        .strip_suffix(')')
        .ok_or("doesn't end the line with the link's `)`")?;
    let (inner, wrapped) = match d.strip_prefix('<') {
        Some(w) => (
            w.strip_suffix('>')
                .ok_or("opens `<` and doesn't close it")?,
            true,
        ),
        None => (d, false),
    };
    if let Some(c) = inner.chars().find(|c| escapes(*c)) {
        return Err(format!(
            "has {c:?} in the link's destination, which ends it early and leaves the rest of \
             the sender's address as Markdown"
        ));
    }
    if inner.bytes().rev().take_while(|&c| c == b'\\').count() % 2 == 1 {
        return Err("ends the destination with a backslash that escapes its close".into());
    }
    if !wrapped && inner.contains(['(', ')']) {
        return Err("has parentheses in a destination not wrapped in `<…>`".into());
    }
    Ok(())
}

/// The real instances: an address whose newline ends the attribution
/// line, and one that closes its `<…>` destination early on the same
/// line. Each writes a link of the sender's choosing into the note.
const BREAKOUT_URL: &str = "https://shop.example.com/p(1)\n\n[Read more](javascript:alert(1))";
const SAME_LINE_URL: &str = "https://a.example/(>) [Read more](javascript:alert(1))";
/// The review's instances: a host that is a backtick, whose title opens a
/// code span over the link's own syntax so the sender's link after it
/// goes live; and a right-to-left override in the address, shown in the
/// title.
const BACKTICK_URL: &str = "https://`/[nytimes.com](https://evil.example/)";
const BIDI_URL: &str = "https://a.example\u{202e}moc.elpmaxe/";

#[test]
fn a_services_address_stays_in_its_link() {
    for url in [BREAKOUT_URL, SAME_LINE_URL, BACKTICK_URL, BIDI_URL] {
        let r = services_law("Scarcity with a schedule.", url);
        if debt("services-url-escapes-its-link") {
            assert!(
                r.is_err(),
                "{BASELINE_PATH} lists `services-url-escapes-its-link`, and {url:?} now stays \
                 in its link: it was fixed (if both cases are). Delete the line (the baseline \
                 only shrinks); the property below then runs with escaping characters too."
            );
        } else {
            assert_eq!(r, Ok(()), "HIG 04 O2: a Services capture's address");
        }
    }
}

/// An address that would leave its link is left out: the quote arrives
/// alone, as it does with no address at all.
#[test]
fn an_address_that_would_leave_its_link_is_left_out() {
    let text = "Scarcity with a schedule.";
    for url in [
        BREAKOUT_URL,
        SAME_LINE_URL,
        "https://a.example/x [y](z:w)",
        "https://a.example/\tx",
        "https://a.example/<b>",
        "https://a.example/\u{0}",
        BACKTICK_URL,
        BIDI_URL,
        "https://a.example/\u{200b}x",
        "https://a.example/x\\",
    ] {
        assert_eq!(
            service_quote(text, Some(url)),
            service_quote(text, None),
            "{url:?}"
        );
    }
    // A plain address, or one with parentheses, is kept.
    for url in [
        "https://shop.example.com/p(1)",
        "  https://a.example/b?q=1#f\n",
    ] {
        assert_ne!(
            service_quote(text, Some(url)),
            service_quote(text, None),
            "{url:?}"
        );
    }
}

proptest! {
    #[test]
    fn a_services_capture_never_panics_or_spills(
        text in any::<String>(),
        url in hostile_url(!debt("services-url-escapes-its-link")),
    ) {
        let r = services_law(&text, &url);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }
}

// ==== the scan ====

/// The baseline: the reviewed ways in, and today's debts.
struct Baseline {
    /// `(path under crates/, kind)`.
    entries: Vec<(String, String)>,
    debts: Vec<String>,
}

fn parse_baseline(text: &str) -> Baseline {
    let mut b = Baseline {
        entries: vec![],
        debts: vec![],
    };
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (head, reason) = line
            .split_once(" | ")
            .unwrap_or_else(|| panic!("{BASELINE_PATH} line {}: no ` | <reason>`", n + 1));
        assert!(!reason.trim().is_empty(), "line {}: empty reason", n + 1);
        match head.split_once(' ') {
            Some(("entry", rest)) => {
                let (path, kind) = rest
                    .split_once(' ')
                    .unwrap_or_else(|| panic!("line {}: `entry <path> <kind> | …`", n + 1));
                b.entries.push((path.to_string(), kind.trim().to_string()));
            }
            Some(("debt", id)) => b.debts.push(id.trim().to_string()),
            _ => panic!("{BASELINE_PATH} line {}: `entry …` or `debt …`", n + 1),
        }
    }
    b
}

fn baseline() -> Baseline {
    parse_baseline(BASELINE)
}

/// The ways an outside URL gets in.
const ENTRY_CALLS: &[(&str, &str)] = &[
    (".on_open_urls(", "url-scheme"),
    ("setServicesProvider", "services"),
];

fn code(text: &str) -> String {
    text.lines()
        .map(|l| match l.find("//") {
            Some(i) if !l[..i].ends_with(':') => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What's wrong in `files` (path under `crates/` → product source, test
/// tails cut), as `(id, why)`, against the baseline's entries. Debts are
/// ids here, compared by the caller.
fn scan(files: &[(String, String)], b: &Baseline) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut found_entries = Vec::new();
    for (path, text) in files {
        let text = code(text);
        for (call, kind) in ENTRY_CALLS {
            if text.contains(call) {
                found_entries.push((path.clone(), kind.to_string()));
            }
        }
    }
    for e in &found_entries {
        if !b.entries.contains(e) {
            out.push((
                format!("entry {} {}", e.0, e.1),
                format!(
                    "crates/{} lets outside URLs in ({}), and isn't a reviewed entry. Route \
                     what it receives through `deeplink::parse` to a panel, then add \
                     `entry {} {} | <what it opens>` to {BASELINE_PATH}.",
                    e.0, e.1, e.0, e.1
                ),
            ));
        }
    }
    for e in &b.entries {
        if !found_entries.contains(e) {
            out.push((
                format!("stale entry {} {}", e.0, e.1),
                format!(
                    "{BASELINE_PATH} lists `entry {} {}`, and that file no longer lets URLs in \
                     that way. Delete or correct the line.",
                    e.0, e.1
                ),
            ));
        }
    }
    let is_deeplink =
        |p: &str| p == "blyg-app/src/deeplink.rs" || p.starts_with("blyg-app/src/deeplink/");
    for (path, text) in files {
        let entry = found_entries.iter().any(|(p, _)| p == path);
        if (entry || is_deeplink(path)) && code(text).to_lowercase().contains("backend") {
            out.push((
                format!("writes-reach {path}"),
                format!(
                    "crates/{path} handles outside URLs and names the backend: a route must \
                     only open a panel, and the panel saves on the user's action. Move the \
                     backend call behind the panel."
                ),
            ));
        }
    }
    let parse = files.iter().any(|(p, t)| {
        let t = code(t);
        is_deeplink(p) && t.contains("pub fn parse(") && t.contains("enum Route")
    });
    if !parse {
        out.push((
            "missing deeplink::parse".to_string(),
            format!(
                "`{SCHEME}://` is Burrow's URL scheme (the HIG plan's Decisions), and there is \
                 no `deeplink` module with `pub fn parse(` and `enum Route`. Build it (04:T3) \
                 and hold it to `parse_law` over `hostile_url` here."
            ),
        ));
    }
    for (path, text) in files {
        let t = code(text);
        if t.contains(".on_open_urls(") && !t.contains("deeplink::parse") {
            out.push((
                format!("unparsed url-scheme {path}"),
                format!(
                    "crates/{path} receives URLs (`.on_open_urls(`) without `deeplink::parse`: \
                     each URL must become a route or a refusal before anything acts on it."
                ),
            ));
        }
    }
    out
}

fn is_test_file(rel: &str) -> bool {
    rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") || rel.contains("/tests/")
}

fn cut_test_tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for (n, l) in lines.iter().enumerate() {
        if l.starts_with("#[cfg(test)]")
            && lines
                .get(n + 1)
                .is_some_and(|m| m.starts_with("mod ") && m.trim_end().ends_with('{'))
        {
            break;
        }
        out.push_str(l);
        out.push('\n');
    }
    out
}

fn product_files(crates: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            product_files(crates, &p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let rel = p.strip_prefix(crates).unwrap();
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !is_test_file(&rel) {
                let text = std::fs::read_to_string(&p).unwrap();
                out.push((rel, cut_test_tail(&text)));
            }
        }
    }
}

/// Debts a property test checks (with its named instance), not the scan.
const PROPERTY_DEBTS: &[&str] = &["argv-url-runs-an-action", "services-url-escapes-its-link"];

#[test]
fn outside_urls_enter_only_through_reviewed_routes() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = manifest.parent().unwrap();
    let mut files = Vec::new();
    product_files(crates, &manifest.join("src"), &mut files);
    let b = baseline();
    let found = scan(&files, &b);
    let mut bad: Vec<String> = found
        .iter()
        .filter(|(id, _)| !b.debts.contains(id))
        .map(|(id, why)| format!("[{id}] {why}"))
        .collect();
    for d in &b.debts {
        // The properties' debts are checked by their own named instances.
        if !PROPERTY_DEBTS.contains(&d.as_str()) && !found.iter().any(|(id, _)| id == d) {
            bad.push(format!(
                "{BASELINE_PATH} lists `debt {d}`, and it is no longer found: it was fixed. \
                 Delete the line (the baseline only shrinks)."
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "hig_deep_links_tests.rs (HIG 04 O2) found {} problem(s):\n\n{}\n",
        bad.len(),
        bad.join("\n\n")
    );
}

// ==== self-tests ====

/// `service_quote` as it builds the attribution at 0.34.0, cut to that:
/// a web address kept verbatim (only trimmed), wrapped in `<…>` when it
/// has parentheses (`notes::link`, `vm::link_destination` as they were at
/// 0.34.0). A frozen copy on purpose, not a call: it is the mutant the
/// self-tests hold the law to, and today's `vm::link_destination`, which
/// percent-encodes what would end the link, would make it pass.
fn service_quote_0_34(text: &str, url: Option<&str>) -> Option<String> {
    let q = format!("> {}", text.trim());
    let url = url
        .map(str::trim)
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
    Some(match url {
        Some(u) if u.contains(['(', ')']) => format!("{q}\n>\n> — [host](<{u}>)"),
        Some(u) => format!("{q}\n>\n> — [host]({u})"),
        None => q,
    })
}

#[test]
fn the_breakouts_are_caught() {
    let err = services_law_of(service_quote_0_34, "Scarcity.", BREAKOUT_URL).unwrap_err();
    assert!(err.contains("javascript:alert(1)"), "{err}");
    assert!(err.contains("added 4 line(s)"), "{err}");
    // On one line, a `>` closes the `<…>` destination early.
    let err = services_law_of(service_quote_0_34, "Scarcity.", SAME_LINE_URL).unwrap_err();
    assert!(err.contains("has '>' in the link's destination"), "{err}");
    // A plain space in an unwrapped destination ends it too.
    let err =
        services_law_of(service_quote_0_34, "S.", "https://a.example/x [y](z:w)").unwrap_err();
    assert!(err.contains("has ' ' in the link's destination"), "{err}");
    // A backtick or an invisible character in the address.
    let err = services_law_of(service_quote_0_34, "S.", BACKTICK_URL).unwrap_err();
    assert!(err.contains("has '`' in the link's destination"), "{err}");
    let err = services_law_of(service_quote_0_34, "S.", BIDI_URL).unwrap_err();
    assert!(
        err.contains("'\\u{202e}' in the link's destination"),
        "{err}"
    );
    // In the title: the line the review found, and a hidden override.
    let err = one_link("> — [`](<https://`/[nytimes.com](https://evil.example/)>)").unwrap_err();
    assert!(err.contains("backtick in the title"), "{err}");
    assert_eq!(one_link("> — [\\`](<https://a.example/(1)>)"), Ok(()));
    let err = one_link("> — [a\u{202e}b](https://a.example/)").unwrap_err();
    assert!(err.contains("invisible"), "{err}");
    // A backslash before the close escapes it, wrapped or not.
    let err = one_link("> — [a](<https://a.example/(1)\\>)").unwrap_err();
    assert!(err.contains("escapes its close"), "{err}");
    // A well-formed address passes, wrapped or not; a non-web one is refused.
    for url in [
        "https://shop.example.com/p(1)",
        "https://shop.example.com/p?q=1#f",
        "javascript:alert(1)\n[x](y)",
    ] {
        assert_eq!(
            services_law_of(service_quote_0_34, "Scarcity.", url),
            Ok(())
        );
        assert_eq!(services_law("Scarcity.", url), Ok(()));
    }
}

/// The instance the property found at integration: an address whose
/// host is a backslash. Its title is `\\` (an escaped backslash), so the
/// `]` after it ends the title; a checker that read any backslash before
/// a `]` as escaping it found no link.
#[test]
fn an_escaped_backslash_ends_the_title() {
    assert_eq!(one_link("> — [\\\\](https://\\:)"), Ok(()));
    assert_eq!(services_law("!", "https://\\:"), Ok(()));
    // A `]` after one backslash is escaped, and the line has no link.
    assert_eq!(one_link("> — [a\\](b)"), Err("has no `](`".into()));
}

/// The provider at 0.34.0 passes as a listed entry; a URL handler that
/// writes, or skips the parser, or isn't listed, is caught.
#[test]
fn an_unreviewed_or_writing_entry_is_caught() {
    let services = (
        "blyg-app/src/capture_service.rs".to_string(),
        "            let _: () = msg_send![app, setServicesProvider: &*provider];\n".to_string(),
    );
    let deeplink = (
        "blyg-app/src/deeplink.rs".to_string(),
        "pub enum Route { Capture }\npub fn parse(url: &str) -> Option<Route> { None }\n"
            .to_string(),
    );
    let listed = parse_baseline(
        "entry blyg-app/src/capture_service.rs services | the capture panel\n\
         entry blyg-app/src/main.rs url-scheme | the routes\n",
    );
    let ids = |files: &[(String, String)], b: &Baseline| -> Vec<String> {
        scan(files, b).into_iter().map(|(id, _)| id).collect()
    };
    let today = [services.clone()];
    assert_eq!(
        ids(&today, &listed),
        [
            "stale entry blyg-app/src/main.rs url-scheme",
            "missing deeplink::parse"
        ]
    );
    let writing = (
        "blyg-app/src/main.rs".to_string(),
        "    cx.on_open_urls(move |urls| { backend.create_draft(Kind::Fragment, &urls[0]); });\n"
            .to_string(),
    );
    let files = [services.clone(), deeplink.clone(), writing];
    assert_eq!(
        ids(&files, &listed),
        [
            "writes-reach blyg-app/src/main.rs",
            "unparsed url-scheme blyg-app/src/main.rs"
        ]
    );
    let good = (
        "blyg-app/src/main.rs".to_string(),
        "    cx.on_open_urls(|urls| for u in urls { deeplink::parse(&u).map(open) });\n"
            .to_string(),
    );
    assert_eq!(
        ids(&[services, deeplink, good.clone()], &listed),
        Vec::<String>::new()
    );
    assert_eq!(
        ids(&[good], &parse_baseline("")),
        [
            "entry blyg-app/src/main.rs url-scheme",
            "missing deeplink::parse"
        ]
    );
}

#[test]
fn a_parser_is_held_to_the_law() {
    #[derive(Debug, PartialEq)]
    enum R {
        Open(String),
    }
    // Panics on a percent sign it can't decode.
    let panicky = |u: &str| -> Option<R> {
        let rest = u.strip_prefix("blygger://open/")?;
        let i = rest.find('%').map_or(rest.len(), |i| i + 3);
        Some(R::Open(rest[..i].to_string()))
    };
    let to_url = |r: &R| match r {
        R::Open(id) => format!("blygger://open/{id}"),
    };
    assert!(
        parse_law(panicky, to_url, "blygger://open/a%")
            .unwrap_err()
            .contains("panicked")
    );
    // Writes a URL it then reads as another route.
    let plain = |u: &str| {
        u.strip_prefix("blygger://open/")
            .map(|s| R::Open(s.to_string()))
    };
    let with_slash = |r: &R| match r {
        R::Open(id) => format!("blygger://open/{id}/"),
    };
    assert!(
        parse_law(plain, with_slash, "blygger://open/ab")
            .unwrap_err()
            .contains("parses to")
    );
    assert_eq!(parse_law(plain, to_url, "blygger://open/ab"), Ok(()));
    // A refusal is fine.
    assert_eq!(
        parse_law(|_| None::<R>, to_url, "javascript:alert(1)"),
        Ok(())
    );
}

// ==== deeplink::parse (04:T3) ====

proptest! {
    /// O2 for the real parser: any URL is a route or a refusal, never a
    /// panic, and a route survives its own URL.
    #[test]
    fn deeplink_parse_keeps_the_law(url in hostile_url(true)) {
        let r = parse_law(crate::deeplink::parse, crate::deeplink::to_url, &url);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }

    /// The same, for URLs that are ours: the scheme, a route's name, and
    /// hostile pieces in its query and path.
    #[test]
    fn deeplink_parse_keeps_the_law_on_its_own_routes(
        name in prop::sample::select(vec![
            "capture?text=", "capture?url=", "capture?title=", "capture?text=a&url=",
            "open/", "new", "reading", "CAPTURE?TEXT=", "open/%2e%2e",
        ]),
        tail in hostile_url(true),
    ) {
        let url = format!("blygger://{name}{tail}");
        let r = parse_law(crate::deeplink::parse, crate::deeplink::to_url, &url);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }

    /// What a capture route holds can't leave its quote: no control or
    /// invisible character but a line break or a tab in the text, the
    /// address a plain web one, the title one visible line.
    #[test]
    fn a_capture_route_holds_only_clean_text(tail in hostile_url(true)) {
        let url = format!("blygger://capture?text={tail}&url={tail}&title={tail}");
        if let Some(crate::deeplink::Route::Capture { text, url, title }) =
            crate::deeplink::parse(&url)
        {
            prop_assert!(
                !text.chars().any(|c| (c.is_control() && c != '\n' && c != '\t') || invisible(c)),
                "{text:?}"
            );
            if let Some(u) = &url {
                prop_assert!(u.to_ascii_lowercase().starts_with("http"), "{u:?}");
                prop_assert!(!u.chars().any(escapes), "{u:?}");
            }
            if let Some(t) = &title {
                prop_assert!(!t.chars().any(|c| c.is_control() || invisible(c)), "{t:?}");
            }
        }
    }
}

#[test]
fn the_routes_parse() {
    use crate::deeplink::{Route, parse, to_url};
    assert_eq!(parse("blygger://new"), Some(Route::New));
    assert_eq!(parse("BLYGGER:reading/"), Some(Route::Reading));
    assert_eq!(
        parse("blygger://open/01JH2K3M4N5P6Q7R8S9T0V1W2X"),
        Some(Route::Open("01JH2K3M4N5P6Q7R8S9T0V1W2X".into()))
    );
    assert_eq!(
        parse(
            "blygger://capture?text=Low+tide+at%20noon.&url=https%3A%2F%2Fblyg.example.com%2Ft%2Ftides%2F&title=On%20tides"
        ),
        Some(Route::Capture {
            text: "Low tide at noon.".into(),
            url: Some("https://blyg.example.com/t/tides/".into()),
            title: Some("On tides".into()),
        })
    );
    // Not ours, not a route, or holding what a route can't.
    for url in [
        "https://blyg.example.com/new",
        "blygger://publish",
        "blygger://new/x",
        "blygger://open/",
        "blygger://open/..",
        "blygger://open/a%2Fb",
        "blygger://capture?text=%E2",
        "x-blygger://new",
        "",
    ] {
        assert_eq!(parse(url), None, "{url:?}");
    }
    // A web address only: a script or a file is dropped, the text kept.
    assert_eq!(
        parse("blygger://capture?text=a&url=javascript%3Aalert(1)"),
        Some(Route::Capture {
            text: "a".into(),
            url: None,
            title: None
        })
    );
    // Each route writes the URL it is read from.
    for r in [
        Route::New,
        Route::Reading,
        Route::Open("a+c&d=é%".into()),
        Route::Capture {
            text: "line\nline & more = 100%".into(),
            url: Some("https://blyg.example.com/t/a?b=c&d".into()),
            title: Some("Tides & rock pools".into()),
        },
    ] {
        assert_eq!(parse(&to_url(&r)), Some(r.clone()), "{}", to_url(&r));
    }
}

/// What a command line hands over (Windows' registration, `open -a`): its
/// `blygger:` arguments, a stray quote or space trimmed off.
#[test]
fn links_on_the_command_line_are_found() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        crate::deeplink::in_args(&args(&[
            "\"blygger://capture?text=a",
            "+import-opml",
            " BLYGGER:new ",
            "x-blygger://a",
        ])),
        ["blygger://capture?text=a", "BLYGGER:new"]
    );
    assert!(crate::deeplink::in_args(&args(&["--version"])).is_empty());
}

/// A capture link becomes the quote the Services capture would make, or
/// a link to the page with no text.
#[test]
fn a_capture_link_fills_the_panel_as_services_does() {
    use crate::deeplink::capture_text;
    let url = "https://blyg.example.com/t/tides/";
    assert_eq!(
        capture_text("Low at noon.", Some(url), Some("On tides")),
        service_quote("Low at noon.", Some(url))
    );
    assert_eq!(
        capture_text("", Some(url), Some("On tides")).as_deref(),
        Some("[On tides](https://blyg.example.com/t/tides/)")
    );
    assert_eq!(capture_text("  ", None, None), None);
}
