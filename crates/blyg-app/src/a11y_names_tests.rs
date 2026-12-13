//! HIG oracle `01` O1: every click target has a role and a name.
//!
//! VoiceOver, Voice Control, Switch Control and Full Keyboard Access reach
//! a control only through the accessibility tree, and a hand-built `div`
//! with a click handler is not in it as a control unless it says what it is
//! (*voiceover § Descriptions*; *accessibility § Vision*). GPUI already has
//! `.role(…)` and `.aria_label(…)` (AccessKit, on macOS and Windows), and
//! Burrow called neither: the split pane's close button is a bare "×".
//!
//! The check reads every `.on_click(…)` and `.on_mouse_down(…)` in
//! blyg-app's non-test sources and walks out to the whole method chain the
//! handler is on (`div().id(…)…on_click(…)…`). The chain passes when it
//! is built by an `a11y::` helper, or when it calls `.role(…)` (not
//! `Role::GenericContainer`, which GPUI leaves out of the tree) and
//! `.aria_label(…)` (not `""`). A text child is not a name: in the locked
//! GPUI a `&str` child has no role and never enters the tree, and
//! AccessKit names a button only from Label or Image descendants. A chain
//! with only `.on_mouse_down(…)` also needs `.on_click(…)` or
//! `.on_a11y_action(…)`: GPUI gives a node its Click action only for click
//! listeners, so without one VoiceOver can find it and not press it.
//! Today's violations are the reviewed baseline
//! `fixtures/a11y-unlabelled-allow.txt` (`hig_scan_tests` explains the
//! keys, `hig_ratchet_tests` the ratchet).
//!
//! What it does not see: the role, the name and the handler must be on one
//! chain. A role or label set in another statement (`let b =
//! div().role(…); b.on_click(…)`), or on the other side of a closure
//! (`.when(x, |d| d.role(…))`, `.map(|d| d.on_click(…))`), counts as
//! missing. A handler on a gpui-kit widget counts like any other. A label
//! that is an expression is taken as non-empty. It reads the source, not
//! the tree; reading the tree is the `ElementSnapshot` form of this oracle,
//! which waits for the gpui-kit upgrade (`01:A0`).

use crate::hig_ratchet_tests::{Baseline, Measure};
use crate::hig_scan_tests::{
    Found, Hit, call_open, close_of, findings, hits_in, open_of, scan_crate,
};
use crate::key_handlers_tests::is_ident;

const BASELINE: &str = include_str!("../fixtures/a11y-unlabelled-allow.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/a11y-unlabelled-allow.txt";

/// The handlers that make an element a click target.
const HANDLERS: [&str; 2] = ["on_click", "on_mouse_down"];

/// The end of the whitespace-free text before `at`.
fn back_ws(code: &[char], mut at: usize) -> usize {
    while at > 0 && code[at - 1].is_whitespace() {
        at -= 1;
    }
    at
}

/// Back over a path `a::b::c` whose last identifier ends at `end`.
fn back_path(code: &[char], end: usize) -> usize {
    let mut a = end;
    loop {
        while a > 0 && is_ident(code[a - 1]) {
            a -= 1;
        }
        if a >= 2 && code[a - 1] == ':' && code[a - 2] == ':' {
            a -= 2;
        } else {
            return a;
        }
    }
}

/// Where the expression piece ending at `end` starts: `name`, `a::b`,
/// `f(…)`, `m!(…)`, `(…)`, each with any `?` after it. `None` if no piece
/// ends there.
fn piece_before(code: &[char], end: usize) -> Option<usize> {
    let mut j = end;
    while j > 0 && code[j - 1] == '?' {
        j -= 1;
    }
    let last = *code.get(j.checked_sub(1)?)?;
    if matches!(last, ')' | ']') {
        let mut a = open_of(code, j - 1);
        if a > 0 && code[a - 1] == '!' {
            a -= 1;
        }
        if a > 0 && is_ident(code[a - 1]) {
            a = back_path(code, a);
        }
        Some(a)
    } else if is_ident(last) {
        Some(back_path(code, j))
    } else {
        None
    }
}

/// Where the method chain holding the `.` at `dot` starts.
fn chain_start(code: &[char], dot: usize) -> usize {
    let mut dot = dot;
    loop {
        let end = back_ws(code, dot);
        let Some(start) = piece_before(code, end) else {
            return end;
        };
        let before = back_ws(code, start);
        if before > 0 && code[before - 1] == '.' {
            dot = before - 1;
        } else {
            return start;
        }
    }
}

/// The chain's own calls from `start` (not those nested in an argument), as
/// `(name, the argument's open bracket, its close)`.
fn chain_calls(code: &[char], start: usize) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let mut i = start;
    while i < code.len() {
        match code[i] {
            '(' | '[' | '{' => {
                i = close_of(code, i) + 1;
                continue;
            }
            ')' | ']' | '}' | ',' | ';' => break,
            '=' if code.get(i + 1) != Some(&'>') => break,
            '.' => {
                let mut e = i + 1;
                while e < code.len() && is_ident(code[e]) {
                    e += 1;
                }
                let open = {
                    let mut k = e;
                    while k < code.len() && code[k].is_whitespace() {
                        k += 1;
                    }
                    k
                };
                if e > i + 1 && code.get(open) == Some(&'(') {
                    let close = close_of(code, open);
                    out.push((code[i + 1..e].iter().collect(), open, close));
                    i = close + 1;
                    continue;
                }
                i = e.max(i + 1);
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The argument of a call, as the original reads, whitespace collapsed.
fn arg(orig: &[char], open: usize, close: usize) -> String {
    let a: String = orig[open + 1..close].iter().collect();
    a.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The click targets that miss a role, a name or a press action.
fn unnamed_targets(orig: &[char], code: &[char]) -> Vec<Found> {
    let mut sites: Vec<usize> = HANDLERS
        .iter()
        .flat_map(|h| crate::hig_scan_tests::method_calls(code, h))
        .collect();
    sites.sort_unstable();
    let mut out = Vec::new();
    for dot in sites {
        let start = chain_start(code, dot);
        let root: String = code[start..call_open(code, start).min(dot)]
            .iter()
            .collect();
        if root.split("::").any(|seg| seg.trim() == "a11y") {
            continue;
        }
        let calls = chain_calls(code, start);
        let any = |name: &str, ok: &dyn Fn(&str) -> bool| {
            calls
                .iter()
                .any(|(n, o, c)| n == name && ok(&arg(orig, *o, *c)))
        };
        // GPUI drops `GenericContainer` from the tree (gpui-pre's div.rs
        // `a11y_role`), so it is no role.
        let role = any("role", &|a| !a.contains("GenericContainer"));
        // A text child is not a name: a `&str` element has no role and never
        // enters the tree, and AccessKit names a button from its Label or
        // Image descendants only.
        let named = any("aria_label", &|a| {
            !(a.starts_with('"')
                && a.trim_matches(|c| c == '"' || char::is_whitespace(c))
                    .is_empty())
        });
        let handler: String = code[dot + 1..call_open(code, dot)].iter().collect();
        let handler = handler.trim();
        // GPUI gives a node the Click action only for click listeners.
        let pressable =
            handler == "on_click" || any("on_click", &|_| true) || any("on_a11y_action", &|_| true);
        let mut lacks = Vec::new();
        if !role {
            lacks.push("no role");
        }
        if !named {
            lacks.push("no name");
        }
        if !pressable {
            lacks.push("no press action");
        }
        if lacks.is_empty() {
            continue;
        }
        let id = calls
            .iter()
            .find(|(n, _, _)| n == "id")
            .map(|(_, o, c)| format!("{} ", arg(orig, *o, *c)))
            .unwrap_or_default();
        out.push(Found {
            pos: dot,
            key: String::new(),
            what: format!("{id}.{handler}: {}", lacks.join(", ")),
        });
    }
    out
}

/// Every click target says what it is and what it is called.
#[test]
fn every_click_target_has_a_role_and_a_name() {
    let hits = scan_crate(unnamed_targets);
    Baseline {
        oracle: "the click-target names oracle (01 O1)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: Measure::Count,
    }
    .assert(
        &findings(&hits),
        &format!(
            "A click target has a role and a name (HIG voiceover § Descriptions; \
             accessibility § Vision): call `.role(…)` and `.aria_label(…)` on the handler's \
             own chain (or build it with an `a11y::` helper), and lower the function's count \
             in {BASELINE_PATH}."
        ),
    );
}

fn scan(file: &str, src: &str) -> Vec<Hit> {
    hits_in(file, src, unnamed_targets)
}

/// `split.rs`'s header as it was on 2026-12-13: the close button is a bare
/// "×", with no role and no name.
const OLD_SPLIT_HEADER: &str = r#"
impl MainView {
    fn split_header(
        &self,
        title: SharedString,
        drag: Option<DraggedQuote>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let head = div()
            .id("split-header")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(4.))
            .rule_b(&p)
            .font_family(self.chrome())
            .text_size(px(11.5))
            .text_color(p.muted)
            .child(div().flex_1().min_w_0().truncate().child(title))
            .child(
                div()
                    .flex_none()
                    .child(crate::keymap::hint("⌥⌘[ ⌥⌘] switch sides")),
            )
            .child(
                div()
                    .id("split-close")
                    .flex_none()
                    .cursor_pointer()
                    .hover(|h| h.text_color(p.ink))
                    .child("×")
                    .on_click(cx.listener(|this, _, window, cx| this.close_split(window, cx))),
            );
        match drag {
            Some(q) => super::tray::draggable(head.cursor_grab(), q).into_any_element(),
            None => head.into_any_element(),
        }
    }
}
"#;

#[test]
fn the_bare_split_close_is_caught() {
    let hits = scan("split.rs", OLD_SPLIT_HEADER);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].func, "split_header");
    assert_eq!(hits[0].what, r#""split-close" .on_click: no role, no name"#);
    // A role alone names nothing: "×" is not a name.
    let role = OLD_SPLIT_HEADER.replace(
        ".child(\"×\")",
        ".role(Role::Button)\n                    .child(\"×\")",
    );
    let hits = scan("split.rs", &role);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0].what.ends_with("no name"), "{hits:?}");
    // A role and a label pass, before or after the handler.
    let fixed = role.replace(
        ".child(\"×\")",
        ".child(\"×\")\n                    .aria_label(\"Close the split\")",
    );
    assert_eq!(scan("split.rs", &fixed), vec![]);
    // The header's role does not cover the button inside it.
    let outer = OLD_SPLIT_HEADER.replace(
        ".id(\"split-header\")",
        ".id(\"split-header\").role(Role::Group).aria_label(\"Split\")",
    );
    assert_eq!(scan("split.rs", &outer).len(), 1);
}

#[test]
fn text_children_name_nothing_and_helpers_and_closures() {
    let src = r#"
fn f(cx: &mut App) {
    // A worded text child is still no name to AccessKit.
    let a = div().id("pub").role(Role::Button).child("Publish").on_click(go);
    // An a11y helper passes.
    let b = crate::a11y::button("close", "Close").on_click(go);
    let c = a11y::icon_button("x", "Close", "esc").on_mouse_down(MouseButton::Left, go);
    // A handler in a closure is a chain of its own: the role outside
    // doesn't reach it.
    let d = div().role(Role::Button).aria_label("Row").map(|d| d.on_click(go));
    // A handler in a match arm.
    let e = match k {
        A => div().id("arm").on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default()),
        B => div(),
    };
}
"#;
    let what: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.what).collect();
    assert_eq!(
        what,
        [
            r#""pub" .on_click: no name"#,
            ".on_click: no role, no name",
            r#""arm" .on_mouse_down: no role, no name, no press action"#,
        ]
    );
    let lines: Vec<usize> = scan("x.rs", src).into_iter().map(|h| h.line).collect();
    assert_eq!(
        lines,
        [4, 10, 13],
        "the text child (line 4), the closure's handler (10) and the arm's (13)"
    );
}

#[test]
fn a_handler_on_another_statement_misses_the_role() {
    let src = r#"
fn f() {
    let b = div().role(Role::Button).aria_label("Close");
    b.on_click(go)
}
"#;
    assert_eq!(
        scan("x.rs", src)
            .into_iter()
            .map(|h| h.what)
            .collect::<Vec<_>>(),
        [".on_click: no role, no name"]
    );
}

#[test]
fn a_dropped_role_an_empty_label_and_a_mouse_down_alone_fall_short() {
    let src = r#"
fn f() {
    let a = div().role(Role::GenericContainer).aria_label("Row").on_click(go);
    let b = div().role(Role::Button).aria_label("").on_click(go);
    let c = div().role(Role::Button).aria_label("Tab").on_mouse_down(MouseButton::Left, go);
    let d = div()
        .role(Role::Button)
        .aria_label(label)
        .on_mouse_down(MouseButton::Left, keep_focus)
        .on_click(go);
    let e = div()
        .role(Role::Button)
        .aria_label("Tab")
        .on_mouse_down(MouseButton::Left, go)
        .on_a11y_action(Action::Click, go);
}
"#;
    let what: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.what).collect();
    assert_eq!(
        what,
        [
            ".on_click: no role",
            ".on_click: no name",
            ".on_mouse_down: no press action",
        ]
    );
}
