//! 03:M-G: every window asks for its theme as the window it is: each
//! `theme::resolve(` in the app's sources passes
//! `theme_inactive::active(window)`, written in the call. A window that
//! passed `true` would stay loud behind another one, and no test of the
//! main window would notice (About and the capture panel resolve their own
//! theme in their render).
//!
//! The deliberate exceptions are [`LOUD`], each with its reason. So that a
//! theme can't come in another way, the scan also refuses `theme::resolve`
//! imported or passed as a value, and `.pick_for(` outside `theme.rs`,
//! which `resolve` wraps. Limits: it reads text, so `theme` renamed on
//! import isn't seen; nor is `Themes::get`, which Settings' previews use to
//! show a theme by name.
//!
//! And there is one answer to "does this window draw as the one in front":
//! a raw `is_window_active` outside `theme_inactive.rs` is refused, unless
//! [`RAW`] says what it asks instead of that.

use crate::hig_scan_tests::{Found, Hit, call_open, close_of, hits_in, method_calls, scan_crate};
use crate::key_handlers_tests::is_ident;

/// The calls that take the theme's own look whatever the window is, as
/// `(file, fn, why)`.
const LOUD: &[(&str, &str, &str)] = &[(
    "app/looks.rs",
    "take_theme",
    "the reader and browser panes' CSS and the tooltips keep the theme's own colours",
)];

/// Where the window's real state is the question, not how it draws, as
/// `(file, fn, how many, why)`.
const RAW: &[(&str, &str, usize, &str)] = &[
    (
        "app/chrome.rs",
        "follow_activation",
        1,
        "the keyboard is taken back from a WebView only when the window really has it",
    ),
    (
        "capture.rs",
        "new",
        2,
        "clicking away keeps the note: a panel that was never in front wasn't clicked away from",
    ),
    (
        "reading/stream.rs",
        "ensure_stream_timer",
        1,
        "posts are marked read only while someone can be reading them",
    ),
];

const ASKS: &str = "theme_inactive::active(window)";

/// Where the identifier `name` stands whole in `code`.
fn idents(code: &[char], name: &str) -> Vec<usize> {
    let pat: Vec<char> = name.chars().collect();
    (0..code.len().saturating_sub(pat.len()))
        .filter(|&i| {
            code[i..i + pat.len()] == pat[..]
                && (i == 0 || !is_ident(code[i - 1]))
                && !is_ident(code[i + pat.len()])
        })
        .collect()
}

/// Every theme resolved without asking whether its window is in front.
fn loud(_: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    let found = |pos, what: &str| Found {
        pos,
        key: String::new(),
        what: what.into(),
    };
    for at in idents(code, "resolve") {
        // The path before it, back through `theme::` or an import's braces.
        let start = code[..at]
            .iter()
            .rposition(|c| matches!(c, ';' | '}' | '=' | '(' | ')' | ','))
            .map_or(0, |i| i + 1);
        let line = code[..at]
            .iter()
            .rposition(|c| *c == ';')
            .map_or(0, |i| i + 1);
        let before: String = code[start..at]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        let statement: String = code[line..at].iter().collect();
        let imported = statement.trim_start().starts_with("use ") && statement.contains("theme::");
        if !before.ends_with("theme::") && !imported {
            continue;
        }
        let open = at + "resolve".len();
        if imported || code[open] != '(' {
            out.push(found(at, "theme::resolve imported or passed as a value"));
            continue;
        }
        let args: String = code[open..close_of(code, open)]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        if !args.contains(ASKS) {
            out.push(found(at, "doesn't pass theme_inactive::active(window)"));
        }
    }
    for at in method_calls(code, "pick_for") {
        let open = call_open(code, at);
        out.push(found(open, "pick_for called past theme::resolve"));
    }
    out
}

/// Every raw question whether a window is active.
fn raw(_: &[char], code: &[char]) -> Vec<Found> {
    idents(code, "is_window_active")
        .into_iter()
        .map(|pos| Found {
            pos,
            key: String::new(),
            what: "is_window_active asked raw".into(),
        })
        .collect()
}

fn sites() -> Vec<Hit> {
    scan_crate(loud)
        .into_iter()
        .filter(|h| h.file != "theme.rs")
        .collect()
}

#[test]
fn every_window_asks_whether_it_is_in_front() {
    let hits = sites();
    let listed = |h: &Hit| {
        LOUD.iter()
            .any(|(f, func, _)| *f == h.file && *func == h.func)
    };
    let bad: Vec<String> = hits
        .iter()
        .filter(|h| !listed(h))
        .map(|h| format!("{}:{} ({}): {}", h.file, h.line, h.func, h.what))
        .collect();
    assert!(
        bad.is_empty(),
        "a window's theme is resolved without asking whether the window is in front:\n{}\n\
         Pass crate::theme_inactive::active(window) in the call, so the window goes quiet \
         behind another one.",
        bad.join("\n")
    );
    for (file, func, _) in LOUD {
        let n = hits
            .iter()
            .filter(|h| h.file == *file && h.func == *func)
            .count();
        assert_eq!(n, 1, "LOUD lists one call in {file} {func}");
    }
}

/// About and the capture panel with the flag hard-coded, as they could
/// have been with every other test passing; and the ways round the call.
#[test]
fn the_scan_catches_a_hard_coded_flag() {
    for (file, src, calls) in [
        ("about/mod.rs", include_str!("../about/mod.rs"), 1),
        ("capture.rs", include_str!("../capture.rs"), 2),
    ] {
        assert_eq!(hits_in(file, src, loud), [], "{file} asks today");
        let asks = format!("crate::{ASKS}");
        assert_eq!(src.matches(&asks).count(), calls, "{file}");
        let hard = src.replace(&asks, "true");
        assert_eq!(hits_in(file, &hard, loud).len(), calls, "{file}");
    }
    let n = |src: &str| hits_in("x.rs", src, loud).len();
    assert_eq!(n("use crate::theme::{Palette, resolve};\n"), 1);
    assert_eq!(n("use crate::theme::resolve;\n"), 1);
    assert_eq!(n("fn f() { let r = crate::theme::resolve; }\n"), 1);
    assert_eq!(n("fn f() { themes(cx).pick_for(p, a, d, true); }\n"), 1);
    assert_eq!(
        n("fn f() { registry.resolve(id); url::resolve(a, true); }\n"),
        0
    );
}

#[test]
fn one_predicate_says_a_window_draws_as_in_front() {
    let mut hits = scan_crate(raw);
    hits.retain(|h| h.file != "theme_inactive.rs");
    let listed = |h: &Hit| {
        RAW.iter()
            .any(|(f, func, ..)| *f == h.file && *func == h.func)
    };
    let bad: Vec<String> = hits
        .iter()
        .filter(|h| !listed(h))
        .map(|h| format!("{}:{} ({}): {}", h.file, h.line, h.func, h.what))
        .collect();
    assert!(
        bad.is_empty(),
        "how a window draws follows theme_inactive::active(window), not the raw state:\n{}\n\
         Where the real state is the question, add the fn to RAW with the reason.",
        bad.join("\n")
    );
    for (file, func, count, _) in RAW {
        let n = hits
            .iter()
            .filter(|h| h.file == *file && h.func == *func)
            .count();
        assert_eq!(n, *count, "RAW's count for {file} {func}");
    }
}

/// The focus ring's gate as it was written beside this one.
#[test]
fn the_scan_catches_a_raw_gate() {
    let n = |src: &str| hits_in("x.rs", src, raw).len();
    assert_eq!(
        n(
            "fn f() { x.filter(|_| window.last_input_was_keyboard() && window.is_window_active()); }\n"
        ),
        1
    );
    assert_eq!(n("fn f() { x.filter(Window::is_window_active); }\n"), 1);
    assert_eq!(n("fn f() { crate::theme_inactive::active(window); }\n"), 0);
}
