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
//! handler is on (`div().id(…)…on_click(…)…`). The chain has a role and
//! a name when its root is one of the `a11y::` *control* constructors
//! (`CONTROLS`), called by its `a11y::` path, directly or through one
//! level of local helper (the nearest `let` closure of that name in the
//! same `fn`, else the file's `fn` or method of that name, every one of
//! which must return such a chain); then a literal id (or a tuple id's
//! name) must be `area.thing` and a literal label must have a letter or a
//! digit. Any other `a11y::` root (`decorative`, `list`, `dialog`, …) is
//! refused a click (it is no control) but may take a mouse-down alone.
//! Otherwise the chain calls `.role(…)` (not `Role::GenericContainer`,
//! which GPUI leaves out of the tree) and `.aria_label(…)` (a literal must
//! name something: not `""`, not "×"). A text child is not a name: in the locked
//! GPUI a `&str` child has no role and never enters the tree, and
//! AccessKit names a button only from Label or Image descendants. A chain
//! with only `.on_mouse_down(…)` also needs `.on_click(…)` or
//! `.on_a11y_action(…)`: GPUI gives a node its Click action only for click
//! listeners, so without one VoiceOver can find it and not press it. (A
//! control answers a press with a click, so its mouse-down will do.) And
//! the other way round: a control with neither says `.without_press()`.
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

/// The `a11y::` constructors that make a click target (a control). The
/// others (`list`, `group`, `dialog`, `heading`, `decorative`, …) are
/// containers or content, and a click handler on one is refused.
pub(crate) const CONTROLS: &[&str] = &[
    "button",
    "action_button",
    "toggle",
    "checkbox",
    "switch",
    "disclosure",
    "link",
    "link_answering",
    "row",
    "row_answering",
    "tab",
    "tree_item",
    "menu_item",
    "splitter",
    "radio",
];

/// A chain rooted at an `a11y::` constructor: which one, and its first two
/// arguments (the id and the label) as written.
#[derive(Debug)]
struct A11yRoot {
    ctor: String,
    id: Option<String>,
    label: Option<String>,
}

impl A11yRoot {
    /// A literal id without a dot (the `area.thing` convention), or a
    /// literal label that names nothing.
    fn literal_faults(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(id) = &self.id
            && let Some(text) = literal(first_of_tuple(id))
            && !is_area_thing(text)
        {
            out.push(format!("AX id {id} is not area.thing"));
        }
        if let Some(label) = &self.label
            && literal_names_something(label) == Some(false)
        {
            out.push(format!("label {label} names nothing"));
        }
        out
    }
}

/// `("area.thing", id)`'s first element; any other argument as it is.
fn first_of_tuple(arg: &str) -> &str {
    let a = arg.trim();
    match a.strip_prefix('(') {
        Some(inner) => inner.split(',').next().unwrap_or("").trim(),
        None => a,
    }
}

/// `area.thing`: text on both sides of a dot.
fn is_area_thing(id: &str) -> bool {
    id.split_once('.')
        .is_some_and(|(area, thing)| !area.is_empty() && !thing.is_empty())
}

/// The text of a plain string literal, `None` for anything else.
fn literal(arg: &str) -> Option<&str> {
    let a = arg.trim();
    (a.len() >= 2 && a.starts_with('"') && a.ends_with('"')).then(|| &a[1..a.len() - 1])
}

/// For a literal: whether it names something, by `a11y::names_something`'s
/// rule. `None` for an expression.
fn literal_names_something(arg: &str) -> Option<bool> {
    literal(arg).map(crate::a11y::names_something)
}

/// The top-level arguments of the call whose `(` is at `open`.
fn args(orig: &[char], code: &[char], open: usize) -> Vec<String> {
    let close = close_of(code, open);
    let mut out = Vec::new();
    let (mut depth, mut from) = (0i32, open + 1);
    for i in open + 1..close {
        match code[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(orig[from..i].iter().collect::<String>().trim().to_string());
                from = i + 1;
            }
            _ => {}
        }
    }
    let last: String = orig[from..close].iter().collect();
    if !last.trim().is_empty() {
        out.push(last.trim().to_string());
    }
    out
}

/// The `a11y::` constructor the chain starting at `start` is rooted at.
fn a11y_root(orig: &[char], code: &[char], start: usize) -> Option<A11yRoot> {
    let open = call_open(code, start);
    let root: String = code[start..open].iter().collect();
    let segs: Vec<&str> = root.split("::").map(str::trim).collect();
    let n = segs.len();
    if n < 2 || segs[n - 2] != "a11y" {
        return None;
    }
    let mut a = args(orig, code, open).into_iter();
    Some(A11yRoot {
        ctor: segs[n - 1].to_string(),
        id: a.next(),
        label: a.next(),
    })
}

/// Where the returned expression of the closure or fn body starting at
/// `at` (after `|params|`, or at a `{`) begins: the body itself, or after
/// the last `;` at a block's top level.
fn tail_of(code: &[char], at: usize) -> usize {
    let skip = |mut i: usize| {
        while i < code.len() && code[i].is_whitespace() {
            i += 1;
        }
        i
    };
    let body = skip(at);
    if code.get(body) != Some(&'{') {
        return body;
    }
    let close = close_of(code, body);
    let (mut depth, mut tail) = (0i32, body + 1);
    for (k, &c) in code.iter().enumerate().take(close).skip(body + 1) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth == 0 => tail = k + 1,
            _ => {}
        }
    }
    skip(tail)
}

/// Where each match of `pat` in `code` ends, where it stands as whole
/// words (not inside a longer identifier).
fn ends_of(code: &[char], pat: &str) -> Vec<usize> {
    let pat: Vec<char> = pat.chars().collect();
    let is_ident = crate::key_handlers_tests::is_ident;
    (0..code.len().saturating_sub(pat.len() - 1))
        .filter(|&i| code[i..i + pat.len()] == pat[..])
        .filter(|&i| i == 0 || !is_ident(code[i - 1]))
        .map(|i| i + pat.len())
        .collect()
}

/// The body `{` of the innermost `fn` around `at`.
fn enclosing_fn_body(code: &[char], at: usize) -> Option<usize> {
    ends_of(code, "fn ")
        .into_iter()
        .filter(|&f| f < at)
        .filter_map(|f| {
            let params = (f..code.len()).find(|&k| code[k] == '(')?;
            let open =
                (close_of(code, params)..code.len()).find(|&k| code[k] == '{' || code[k] == ';')?;
            (code[open] == '{' && open < at && close_of(code, open) > at).then_some(open)
        })
        .max()
}

/// The bodies of every `fn name(..)` or `fn name<..>(..)` in the file.
fn fn_bodies(code: &[char], name: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for pat in [format!("fn {name}("), format!("fn {name}<")] {
        for end in ends_of(code, &pat) {
            let Some(params) = (end - 1..code.len()).find(|&k| code[k] == '(') else {
                continue;
            };
            let close = close_of(code, params);
            if let Some(open) = (close..code.len()).find(|&k| code[k] == '{' || code[k] == ';')
                && code[open] == '{'
            {
                out.push(open);
            }
        }
    }
    out
}

/// One level of indirection for a chain whose root `root` (the text before
/// its first `(`) is a local name at `at`:
/// - `name`: the nearest `let name = |..| …` before it in its own fn; with
///   none, the file's `fn name`;
/// - `self.name` or `Self::name`: the file's `fn name`.
///
/// Every `fn name` found must return a chain rooted at an `a11y::`
/// constructor (methods of the same name in two impls can't be told apart
/// here), and a closure's own returned chain must be.
fn resolve_local(orig: &[char], code: &[char], root: &str, at: usize) -> Option<A11yRoot> {
    let is_ident = crate::key_handlers_tests::is_ident;
    let (name, method) = match root
        .strip_prefix("self.")
        .or_else(|| root.strip_prefix("Self::"))
    {
        Some(n) => (n.trim(), true),
        None => (root, false),
    };
    if name.is_empty() || !name.chars().all(is_ident) {
        return None;
    }
    let lets = if method {
        Vec::new()
    } else {
        ends_of(code, &format!("let {name} ="))
    };
    let fns = fn_bodies(code, name);
    if lets.is_empty() && fns.is_empty() {
        return None;
    }
    if !method {
        let from = enclosing_fn_body(code, at).unwrap_or(0);
        let nearest = lets.into_iter().filter(|&e| e > from && e < at).max();
        if let Some(after_eq) = nearest {
            // `|params|` or `move |params|`, then the body.
            let mut i = after_eq;
            while code.get(i).is_some_and(|c| c.is_whitespace()) {
                i += 1;
            }
            if code[i..].starts_with(&['m', 'o', 'v', 'e']) {
                i += 4;
                while code.get(i).is_some_and(|c| c.is_whitespace()) {
                    i += 1;
                }
            }
            if code.get(i) != Some(&'|') {
                return None;
            }
            let end = (i + 1..code.len()).find(|&k| code[k] == '|')?;
            return a11y_root(orig, code, tail_of(code, end + 1));
        }
    }
    let roots: Vec<Option<A11yRoot>> = fns
        .into_iter()
        .map(|open| a11y_root(orig, code, tail_of(code, open)))
        .collect();
    if roots.is_empty() || roots.iter().any(Option::is_none) {
        return None;
    }
    roots.into_iter().next().flatten()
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
        let calls = chain_calls(code, start);
        let any = |name: &str, ok: &dyn Fn(&str) -> bool| {
            calls
                .iter()
                .any(|(n, o, c)| n == name && ok(&arg(orig, *o, *c)))
        };
        let mut lacks = Vec::new();
        // An `a11y::` constructor at the root, or one a same-file helper
        // returns (`tab(..).on_click(..)` with `let tab = |..| a11y::toggle(..)…`).
        let helper = a11y_root(orig, code, start).or_else(|| {
            let root: String = code[start..call_open(code, start).min(dot)]
                .iter()
                .collect();
            resolve_local(orig, code, root.trim(), start)
        });
        let handler: String = code[dot + 1..call_open(code, dot)].iter().collect();
        let handler = handler.trim();
        let clicks = handler == "on_click" || any("on_click", &|_| true);
        let (role, named) = match &helper {
            Some(h) if CONTROLS.contains(&h.ctor.as_str()) => {
                lacks.extend(h.literal_faults());
                (true, true)
            }
            // A container may take a mouse-down (to swallow it, or to
            // focus), but a click makes it a control it isn't.
            Some(_) if !clicks => continue,
            Some(h) => {
                lacks.push(format!("a11y::{} is not a control", h.ctor));
                (true, true)
            }
            None => (
                // GPUI drops `GenericContainer` from the tree (gpui-pre's
                // div.rs `a11y_role`), so it is no role.
                any("role", &|a| !a.contains("GenericContainer")),
                // A text child is not a name: a `&str` element has no role
                // and never enters the tree, and AccessKit names a button
                // from its Label or Image descendants only. A literal label
                // must name something ("×" doesn't).
                any("aria_label", &|a| literal_names_something(a) != Some(false)),
            ),
        };
        // GPUI gives a node the Click action only for click listeners; a
        // control answers a press with a click, mouse-down and all.
        let control = helper.as_ref();
        let control =
            control.is_some_and(|h| h.ctor != "splitter" && CONTROLS.contains(&h.ctor.as_str()));
        let pressable = clicks || control || any("on_a11y_action", &|_| true);
        if !role {
            lacks.push("no role".into());
        }
        if !named {
            lacks.push("no name".into());
        }
        if !pressable {
            lacks.push("no press action".into());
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
    // An a11y control passes.
    let b = crate::a11y::button("x.close", "Close").on_click(go);
    // So does one a mouse-down works: its press is a click, with both.
    let c = a11y::action_button("x.esc", "Close", "Esc").on_mouse_down(MouseButton::Left, go);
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
        [4, 11, 14],
        "the text child (line 4), the closure's handler (11) \
         and the arm's (14)"
    );
}

#[test]
fn only_control_constructors_pass_and_their_literals_are_checked() {
    let src = r#"
fn f() {
    let a = a11y::decorative().id("x.orn").on_click(go);
    let b = a11y::list("x.list", "Posts").on_click(go);
    let c = a11y::button("x.close", "×").on_click(go);
    let d = a11y::button("close", "Close").on_click(go);
    let e = a11y::row(("posts.row", id), title, true).on_click(go);
    let f = div().id("y").role(Role::Button).aria_label("×").on_click(go);
    let g = a11y::toggle(format!("x.{name}"), label, on).on_click(go);
}
"#;
    let what: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.what).collect();
    assert_eq!(
        what,
        [
            r#""x.orn" .on_click: a11y::decorative is not a control"#,
            ".on_click: a11y::list is not a control",
            r#".on_click: label "×" names nothing"#,
            r#".on_click: AX id "close" is not area.thing"#,
            r#""y" .on_click: no name"#,
        ]
    );
}

#[test]
fn a_radio_is_a_control() {
    let src = r#"
fn f() {
    let a = a11y::radio(("site.order", i), title, on).on_click(go);
    let b = a11y::radio_group("site.order", "Order").on_click(go);
}
"#;
    let what: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.what).collect();
    assert_eq!(what, [".on_click: a11y::radio_group is not a control"]);
}

#[test]
fn a_local_builder_resolves_one_level() {
    let src = r#"
fn f() {
    let chip = |id: &'static str, label: &'static str| {
        let x = 1;
        crate::a11y::button(id, label).px(px(10.))
    };
    let plain = |id: &'static str| div().id(id).px(px(10.));
    let a = chip("x.on", "On").on_click(go);
    let b = plain("x.off").on_click(go);
    let c = row_of("x.r").on_click(go);
    let d = bare("x.b").on_click(go);
}

fn row_of(id: &'static str) -> Stateful<Div> {
    a11y::toggle(id, "Row", false).w_full()
}

fn bare(id: &'static str) -> Stateful<Div> {
    div().id(id)
}
"#;
    let found: Vec<(usize, String)> = scan("x.rs", src)
        .into_iter()
        .map(|h| (h.line, h.what))
        .collect();
    assert_eq!(
        found,
        [
            (9, ".on_click: no role, no name".to_string()),
            (11, ".on_click: no role, no name".to_string()),
        ],
        "the a11y closure (8) and fn (10) pass; the plain ones don't"
    );
}

#[test]
fn a_closure_resolves_to_its_own_fns_nearest_let() {
    let src = r#"
fn a() {
    let chip = |id: &'static str| a11y::button(id, "On");
    let x = chip("x.on").on_click(go);
}

fn b() {
    let chip = |id: &'static str| div().id(id);
    let y = chip("x.off").on_click(go);
}

fn c() {
    let chip = |id: &'static str| div().id(id);
    let chip = |id: &'static str| a11y::button(id, "On");
    let z = chip("x.on").on_click(go);
}
"#;
    let lines: Vec<usize> = scan("x.rs", src).into_iter().map(|h| h.line).collect();
    assert_eq!(
        lines,
        [9],
        "fn b's plain chip, not fn a's a11y one, nor c's shadowed one"
    );
}

#[test]
fn methods_and_generic_fns_resolve_too() {
    let src = r#"
impl V {
    fn chip<T: Into<SharedString>>(&self, id: &'static str, label: T) -> Stateful<Div> {
        a11y::button(id, label).px(px(10.))
    }
    fn bare(&self) -> Stateful<Div> {
        div().id("x.b")
    }
    fn render(&self) {
        let a = self.chip("x.on", "On").on_click(go);
        let b = Self::chip(self, "x.off", "Off").on_click(go);
        let c = self.bare().on_click(go);
    }
}
"#;
    let lines: Vec<usize> = scan("x.rs", src).into_iter().map(|h| h.line).collect();
    assert_eq!(lines, [12], "only the bare one");
}

#[test]
fn the_a11y_path_is_required_and_containers_may_take_a_mouse_down() {
    let src = r#"
use crate::a11y::button;
fn f() {
    let a = button("x.close", "Close").on_click(go);
    let b = a11y::dialog("x.sheet", title).on_mouse_down(MouseButton::Left, swallow);
    let c = a11y::list("x.list", "Posts").on_mouse_down(MouseButton::Left, focus).on_click(go);
}
"#;
    let what: Vec<(usize, String)> = scan("x.rs", src)
        .into_iter()
        .map(|h| (h.line, h.what))
        .collect();
    assert_eq!(
        what,
        [
            (4, ".on_click: no role, no name".to_string()),
            (6, ".on_mouse_down: a11y::list is not a control".to_string()),
            (6, ".on_click: a11y::list is not a control".to_string()),
        ],
        "an imported `button` is no `a11y::` root; the dialog's mouse-down passes"
    );
}

#[test]
fn an_ax_id_has_text_on_both_sides_of_a_dot_in_a_tuple_too() {
    let src = r#"
fn f() {
    let a = a11y::row(("row", id), title, true).on_click(go);
    let b = a11y::row(("posts.row", id), title, true).on_click(go);
    let c = a11y::button("x.", "Close").on_click(go);
    let d = a11y::button(".x", "Close").on_click(go);
    let e = a11y::button("x.wave", "🌊").on_click(go);
}
"#;
    let what: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.what).collect();
    assert_eq!(
        what,
        [
            r#".on_click: AX id ("row", id) is not area.thing"#,
            r#".on_click: AX id "x." is not area.thing"#,
            r#".on_click: AX id ".x" is not area.thing"#,
            r#".on_click: label "🌊" names nothing"#,
        ]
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

// ------------------------------------------------- what offers a press

/// What an element of its own chain can be given in.
const ON_ITSELF: [&str; 4] = ["when", "when_some", "when_none", "map"];
/// What says a control has no press: never, and not now.
const NO_PRESS: [&str; 2] = ["without_press", "ax_disabled"];

/// Whether the chain at `start` calls one of `names`, itself or in what it
/// gives itself in a `when` or a `map` (not in its children).
fn chain_has(code: &[char], start: usize, names: &[&str]) -> bool {
    chain_calls(code, start).iter().any(|(name, open, close)| {
        names.contains(&name.as_str())
            || ON_ITSELF.contains(&name.as_str())
                && names.iter().any(|n| {
                    let dots = crate::hig_scan_tests::method_calls(code, n).into_iter();
                    let mut dots = dots.filter(|d| d > open && d < close);
                    dots.any(|d| !in_a_child(code, *open, d))
                })
    })
}

/// Whether `at` is in an argument of `.child(…)` or `.children(…)` within
/// what `open` opens.
fn in_a_child(code: &[char], open: usize, at: usize) -> bool {
    ["child", "children"].iter().any(|n| {
        let dots = crate::hig_scan_tests::method_calls(code, n).into_iter();
        let mut dots = dots.filter(|&d| d > open && d < at);
        dots.any(|d| close_of(code, call_open(code, d)) > at)
    })
}

/// The name a chain at `start` gets: `let name = <chain>`, or a closure or
/// a `fn` of that name returns it.
fn named_as(code: &[char], start: usize) -> Option<(String, bool)> {
    let word = |from: usize| -> String {
        let name = code[from..].iter().take_while(|c| is_ident(**c));
        name.collect()
    };
    let mut lets: Vec<usize> = ends_of(code, "let ");
    lets.retain(|&l| l < start);
    for &l in lets.iter().rev() {
        let l = if code[l..].starts_with(&['m', 'u', 't', ' ']) {
            l + 4
        } else {
            l
        };
        let name = word(l);
        let mut i = l + name.len();
        while code.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        if name.is_empty() || code.get(i) != Some(&'=') {
            continue;
        }
        i += 1;
        while code[i].is_whitespace() {
            i += 1;
        }
        if i == start {
            return Some((name, false));
        }
        if code[i..].starts_with(&['m', 'o', 'v', 'e', ' ']) {
            i += 5;
        }
        if code[i] == '|'
            && let Some(end) = (i + 1..code.len()).find(|&k| code[k] == '|')
            && tail_of(code, end + 1) == start
        {
            return Some((name, true));
        }
    }
    ends_of(code, "fn ").into_iter().find_map(|f| {
        let name = word(f);
        let open = fn_bodies(code, &name);
        open.iter()
            .any(|&o| tail_of(code, o) == start)
            .then_some((name, true))
    })
}

/// What is wrong with the press of the control whose chain starts at
/// `start`: `None` when it says what it does.
fn press_fault(code: &[char], start: usize, deep: usize) -> Option<(usize, String)> {
    let handled = chain_has(code, start, &HANDLERS);
    let never = chain_calls(code, start)
        .iter()
        .any(|(n, _, _)| n == NO_PRESS[0]);
    if never && handled {
        return Some((
            start,
            "has a click handler, and says `without_press`".into(),
        ));
    }
    if handled || chain_has(code, start, &NO_PRESS) {
        return None;
    }
    let fault = || Some((start, "offers a press that does nothing".to_string()));
    let Some((name, built)) = named_as(code, start).filter(|_| deep < 3) else {
        return fault();
    };
    let body = match enclosing_fn_body(code, start) {
        Some(open) => open..close_of(code, open),
        None => 0..code.len(),
    };
    if !built {
        // One of the chains that go on from it gives it its handler.
        let goes_on = ends_of(code, &name).into_iter().filter(|e| {
            let next = code[*e..].iter().find(|c| !c.is_whitespace());
            *e > start && body.contains(e) && next == Some(&'.')
        });
        let says: Vec<&str> = HANDLERS.into_iter().chain(NO_PRESS).collect();
        let mut goes_on = goes_on.map(|e| e - name.chars().count());
        return match goes_on.any(|a| chain_has(code, a, &says)) {
            true => None,
            false => fault(),
        };
    }
    let is_fn = !ends_of(code, &format!("let {name} ="))
        .iter()
        .any(|l| body.contains(l));
    let uses: Vec<usize> = ends_of(code, &format!("{name}("))
        .into_iter()
        .filter(|e| is_fn || body.contains(e))
        .filter_map(|e| {
            let a = back_path(code, e - 1);
            let path: String = code[a..e - 1].iter().collect();
            match code[..a] {
                [.., 's', 'e', 'l', 'f', '.'] if is_fn => Some(chain_start(code, a - 1)),
                [.., '.'] | [.., 'f', 'n', ' '] => None,
                _ => (path == name || path == format!("Self::{name}")).then_some(a),
            }
        })
        .collect();
    if uses.is_empty() {
        return fault();
    }
    uses.into_iter()
        .find_map(|u| press_fault(code, u, deep + 1))
}

fn idle_presses(_: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for end in ends_of(code, "a11y::") {
        let name: String = code[end..].iter().take_while(|c| is_ident(**c)).collect();
        if !CONTROLS.contains(&name.as_str()) || name == "splitter" {
            continue;
        }
        let start = back_path(code, end + name.len());
        if let Some((pos, what)) = press_fault(code, start, 0) {
            out.push(Found {
                pos,
                key: String::new(),
                what: format!("a11y::{name}: {what}"),
            });
        }
    }
    out
}

/// What each control of `body` is told, by the scan's own rules.
#[cfg(test)]
fn press_faults(body: &str) -> Vec<String> {
    let hits = hits_in("x.rs", &format!("fn f() {{\n{body}\n}}\n"), idle_presses);
    hits.into_iter().map(|h| h.what).collect()
}

#[test]
fn a_press_is_offered_by_what_has_one_and_by_nothing_else() {
    let idle = ["a11y::row: offers a press that does nothing"];
    let both = ["a11y::row: has a click handler, and says `without_press`"];
    let row = "a11y::row(\"a.b\", t, on)";
    let none: [&str; 0] = [];
    // A child's handler isn't its own.
    assert_eq!(press_faults(&format!("{row}.child(x.on_click(f))")), idle);
    assert_eq!(
        press_faults(&format!("{row}.when(w, |d| d.child(x.on_click(f)))")),
        idle
    );
    assert_eq!(
        press_faults(&format!("{row}.without_press().on_click(f)")),
        both
    );
    for ok in [
        ".on_click(f)",
        ".on_mouse_down(b, f)",
        ".when(w, |d| d.on_click(f))",
        ".without_press()",
        ".ax_disabled(true)",
        ".when(w, |d| d.without_press()).when(!w, |d| d.on_click(f))",
    ] {
        assert_eq!(press_faults(&format!("{row}{ok}")), none, "{ok}");
    }
    // Through the closure that builds it, at each call.
    let chip = format!("let chip = |t| {row}.map(|d| theme_ext::chip(d));");
    assert_eq!(
        press_faults(&format!("{chip} chip(1).on_click(f); chip(2)")),
        idle
    );
    assert_eq!(press_faults(&format!("{chip} chip(1).on_click(f)")), none);
    let later = format!("let r = {row};");
    assert_eq!(press_faults(&format!("{later} r.child(x)")), idle);
    assert_eq!(
        press_faults(&format!("{later} r.child(x).on_click(f)")),
        none
    );
}

/// A control offers a press if it has one, and only then.
#[test]
fn every_control_offers_the_press_it_has() {
    let hits = scan_crate(idle_presses);
    let all: Vec<String> = hits
        .iter()
        .map(|h| format!("{}:{} ({}) {}", h.file, h.line, h.func, h.what))
        .collect();
    assert!(all.is_empty(), "{}", all.join("\n"));
}
