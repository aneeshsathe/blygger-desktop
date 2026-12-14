//! HIG oracle `01` O3: with Reduce Motion on, every movement and every
//! repeat is a cut.
//!
//! The HIG asks apps to make motion optional and to be cautious with
//! repeating animation (*motion § Best practices*; *accessibility §
//! Cognitive*). `delight.rs` promises "every one of them is a cut" under
//! Reduce Motion, and its own animations keep that promise, but others
//! never asked: the syncing dot pulses forever (`app/chrome.rs`), the
//! status bar shakes on an error, the notes drawer slides, every sheet
//! drops in from above.
//!
//! The check reads every `.with_animation(…)` in blyg-app's non-test
//! sources. One whose arguments call `.repeat()`, or whose closure sets a
//! position or a size (`left`, `top`, `mt`, `w`, … in `SPATIAL`), must sit
//! in the `Moving` branch of `delight::motion(site)`: a `match` arm whose
//! pattern names `Moving` (not `_`, a binding or an alternation), or the
//! branch of an `if` whose condition is `… == Motion::Moving` or `let
//! Motion::Moving = …` (no `||`, no `!`). Any other branch the gate chooses
//! (`Still`, `_`, `else`, `true` of a comparison) is Reduce Motion's, where
//! a moving animation is caught. The gate is `motion(` bare or
//! `delight::motion(`, called in the condition or bound whole to a local
//! of the same function (`let m = delight::motion("x"); match m …`).
//!
//! The older gate, `reduce_motion()` (a call in `GATES`, or a local bound
//! directly from one, `let still = reduce_motion();`), counts either way
//! round: an `if`/`else if`/`else` branch whose chain's condition reads
//! it, or a `match` arm whose scrutinee, pattern or guard does. A gate
//! read elsewhere in the function, or an early `return`, does not count.
//! Fades and colour eases (`opacity`, `bg`, `text_color`) may run either
//! way: Reduce Motion replaces movement with fades. Today's violations are
//! the reviewed baseline `fixtures/reduce-motion-allow.txt`, keyed by what
//! moves (`repeat`, `left`, `mt`, …; `hig_scan_tests` explains the keys,
//! `hig_ratchet_tests` the ratchet).
//!
//! `app/reduce_motion_sites_tests.rs` plays each `motion` site's scene and
//! checks that it went `Still` with Reduce Motion on, and that every site
//! named in the sources has such a test.
//!
//! What it does not prove: that a `reduce_motion()` branch is the one
//! that animates the less (`if reduce_motion() { animate }` passes; the
//! behaviour is `delight.rs`'s and the screenshots' to show), motion made some other way
//! (a timer that moves something, a web view's CSS), or a closure that
//! moves through a helper it calls.
//!
//! On macOS only. `delight::reduce_motion()` reads the system setting on a
//! Mac and `BLYGGER_REDUCE_MOTION` anywhere; on Windows it never reports
//! the system's setting (`system_reduce_motion` is `false` there until
//! `01:A12` reads it), so a gated site cuts on Windows only under the
//! variable. The test's name says so.

use crate::hig_ratchet_tests::{Baseline, Measure};
use crate::hig_scan_tests::{Found, Hit, call_open, close_of, findings, hits_in, scan_crate};
use crate::key_handlers_tests::is_ident;

const BASELINE: &str = include_str!("../fixtures/reduce-motion-allow.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/reduce-motion-allow.txt";

/// Methods that move an element or change its size.
const SPATIAL: [&str; 27] = [
    "left", "right", "top", "bottom", "inset", "mt", "mb", "ml", "mr", "mx", "my", "m", "pt", "pb",
    "pl", "pr", "px", "py", "p", "w", "h", "size", "min_w", "min_h", "max_w", "max_h", "gap",
];

/// Calls that ask whether Reduce Motion is on, either way round (any
/// branch they choose counts). `delight::motion(site)` is the other gate,
/// read more strictly: see [`motion_branch`].
const GATES: [&str; 1] = ["reduce_motion"];

/// `.name` calls in `code[a..b]`, in order, by name.
fn methods_in(code: &[char], a: usize, b: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = a;
    while i < b {
        if code[i] == '.'
            && code
                .get(i + 1)
                .is_some_and(|&c| c.is_alphabetic() || c == '_')
        {
            let mut e = i + 1;
            while e < b && is_ident(code[e]) {
                e += 1;
            }
            let mut k = e;
            while k < b && code[k].is_whitespace() {
                k += 1;
            }
            if code.get(k) == Some(&'(') {
                out.push(code[i + 1..e].iter().collect());
            }
            i = e;
        } else {
            i += 1;
        }
    }
    out
}

/// The text of `code[a..b]`.
fn text(code: &[char], a: usize, b: usize) -> String {
    code[a..b.min(code.len())].iter().collect()
}

/// Whether `word` occurs whole in `hay`.
fn has_word(hay: &str, word: &str) -> bool {
    hay.match_indices(word).any(|(i, _)| {
        let before = hay[..i].chars().next_back();
        let after = hay[i + word.len()..].chars().next();
        before.is_none_or(|c| !is_ident(c)) && after.is_none_or(|c| !is_ident(c))
    })
}

/// Where the `fn` holding `at` starts: the nearest `fn` keyword before it
/// (a nested one, which `enclosing_fns` would name too).
fn fn_start(code: &[char], at: usize) -> usize {
    (0..at)
        .rev()
        .find(|&i| {
            code[i] == 'f'
                && code.get(i + 1) == Some(&'n')
                && code.get(i + 2).is_some_and(|c| c.is_whitespace())
                && (i == 0 || !is_ident(code[i - 1]))
        })
        .unwrap_or(0)
}

/// Locals of the function holding `at`, bound before it directly from a
/// gate: `let still = crate::app::delight::reduce_motion();` (a `!` allowed).
fn gate_locals(code: &[char], at: usize) -> Vec<String> {
    let body = text(code, fn_start(code, at), at);
    let mut out = Vec::new();
    for stmt in body.split([';', '{', '}']) {
        let Some(rest) = stmt.trim_start().strip_prefix("let ") else {
            continue;
        };
        let rest = rest.trim_start().strip_prefix("mut ").unwrap_or(rest);
        let Some((name, expr)) = rest.split_once('=') else {
            continue;
        };
        let path = expr.trim().trim_start_matches('!').trim();
        let Some(path) = path.strip_suffix("()") else {
            continue;
        };
        let last = path.rsplit("::").next().unwrap_or("").trim();
        if GATES.contains(&last) && name.trim().chars().all(is_ident) {
            out.push(name.trim().to_string());
        }
    }
    out
}

/// Whether `code[a..b]` reads a gate: calls one, or names a local bound
/// from one.
fn reads_gate(code: &[char], a: usize, b: usize, locals: &[String]) -> bool {
    let t = text(code, a, b);
    GATES.iter().any(|g| {
        t.match_indices(&format!("{g}("))
            .any(|(i, _)| t[..i].chars().next_back().is_none_or(|c| !is_ident(c)))
    }) || locals.iter().any(|l| has_word(&t, l))
}

/// The keyword that heads the block opening at `open`, if it is `if` or
/// `match`: walks back over the condition (brackets balanced) to the start
/// of the statement. Returns the keyword and where it starts.
fn head_keyword(code: &[char], open: usize) -> Option<(&'static str, usize)> {
    let mut depth = 0i32;
    let mut i = open;
    while i > 0 {
        i -= 1;
        match code[i] {
            ')' | ']' => depth += 1,
            '}' if depth > 0 => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '}' | '(' | '[' | '{' | ';' | ',' => return None,
            c if depth == 0 && is_ident(c) && (i == 0 || !is_ident(code[i - 1])) => {
                let mut e = i;
                while e < open && is_ident(code[e]) {
                    e += 1;
                }
                match text(code, i, e).as_str() {
                    "if" => return Some(("if", i)),
                    "match" => return Some(("match", i)),
                    // `if let …`: the `if` heads it.
                    "let" => {
                        let (word, at) = word_before(code, i);
                        return (word == "if").then_some(("if", at));
                    }
                    "fn" | "return" | "else" => return None,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    None
}

/// The identifier ending just before `at` (whitespace skipped), and where
/// it starts.
fn word_before(code: &[char], at: usize) -> (String, usize) {
    let mut e = at;
    while e > 0 && code[e - 1].is_whitespace() {
        e -= 1;
    }
    let mut a = e;
    while a > 0 && is_ident(code[a - 1]) {
        a -= 1;
    }
    (text(code, a, e), a)
}

/// Whether the `{` at `open` is a branch of an `if … else` chain one of
/// whose conditions, up to this branch, reads a gate.
fn if_branch_reads(code: &[char], open: usize, locals: &[String]) -> bool {
    if_chain_reads(code, open, &|c, a, b| reads_gate(c, a, b, locals))
}

/// Whether the `{` at `open` is a `match` whose scrutinee reads a gate, or
/// whose arm holding `at` has a pattern or guard that does.
fn match_arm_reads(code: &[char], open: usize, at: usize, locals: &[String]) -> bool {
    let Some(("match", kw)) = head_keyword(code, open) else {
        return false;
    };
    if reads_gate(code, kw + 5, open, locals) {
        return true;
    }
    reads_gate(
        code,
        arm_start(code, open, at),
        arm_arrow(code, open, at),
        locals,
    )
}

/// Where the arm holding `at` starts in the `match` block opening at
/// `open`: after the last `,` or braced arm at the block's own depth.
fn arm_start(code: &[char], open: usize, at: usize) -> usize {
    let mut depth = 0i32;
    // Inside a turbofish's `::<…>`, whose commas part no arms.
    let mut angle = 0i32;
    let mut arm = open + 1;
    for (i, &c) in code.iter().enumerate().take(at).skip(open + 1) {
        let after_path = i >= 2 && code[i - 1] == ':' && code[i - 2] == ':';
        match c {
            '<' if after_path || angle > 0 => angle += 1,
            '>' if angle > 0 && !matches!(code[i - 1], '-' | '=') => angle -= 1,
            ',' if angle > 0 => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 && c == '}' {
                    arm = i + 1;
                }
            }
            ',' if depth == 0 => arm = i + 1,
            _ => {}
        }
    }
    arm
}

/// The end of the pattern (and guard) of the arm holding `at`: its `=>`,
/// or its start when there is none before `at`.
fn arm_arrow(code: &[char], open: usize, at: usize) -> usize {
    let arm = arm_start(code, open, at);
    (arm..at)
        .find(|&i| code[i] == '=' && code.get(i + 1) == Some(&'>'))
        .unwrap_or(arm)
}

/// Whether `code[a..b]` calls the `motion` gate: `motion(` bare or as
/// `delight::motion(` (any path before `delight`), not a method
/// (`self.motion(`) or another module's (`x::motion(`).
fn calls_motion(code: &[char], a: usize, b: usize) -> bool {
    let t = text(code, a, b);
    t.match_indices("motion(").any(|(i, _)| {
        let before = &t[..i];
        match before.chars().next_back() {
            None => true,
            Some(c) if is_ident(c) || c == '.' => false,
            Some(':') => before.strip_suffix("delight::").is_some_and(|p| {
                p.chars()
                    .next_back()
                    .is_none_or(|c| !is_ident(c) && c != '.')
            }),
            Some(_) => true,
        }
    })
}

/// Locals of the function holding `at` bound to the `motion` gate's
/// answer and nothing else: `let m = delight::motion("x");`.
fn motion_locals(code: &[char], at: usize) -> Vec<String> {
    let body = text(code, fn_start(code, at), at);
    let mut out = Vec::new();
    for stmt in body.split([';', '{', '}']) {
        let Some(rest) = stmt.trim_start().strip_prefix("let ") else {
            continue;
        };
        let rest = rest.trim_start().strip_prefix("mut ").unwrap_or(rest);
        let Some((name, expr)) = rest.split_once('=') else {
            continue;
        };
        let expr: Vec<char> = expr.trim().chars().collect();
        let Some(open) = text(&expr, 0, expr.len()).find("motion(") else {
            continue;
        };
        let open = text(&expr, 0, expr.len())[..open].chars().count() + "motion".len();
        let path_only = expr[..open - "motion".len()]
            .iter()
            .all(|&c| is_ident(c) || c == ':');
        let whole_call = close_of(&expr, open) + 1 == expr.len();
        if path_only
            && whole_call
            && calls_motion(&expr, 0, expr.len())
            && name.trim().chars().all(is_ident)
        {
            out.push(name.trim().to_string());
        }
    }
    out
}

/// Whether `code[a..b]` reads the `motion` gate: calls it, or names a
/// local bound to its answer.
fn reads_motion(code: &[char], a: usize, b: usize, locals: &[String]) -> bool {
    calls_motion(code, a, b) || locals.iter().any(|l| has_word(&text(code, a, b), l))
}

/// Whether an `if` condition chooses `Moving` and nothing else:
/// `… == Motion::Moving` or `let Motion::Moving = …`, with no `||` or `!`
/// that could let the branch run without it.
fn condition_is_moving(cond: &str) -> bool {
    let cond = cond.trim();
    if cond.contains("||") || cond.replace("!=", "").contains('!') {
        return false;
    }
    if let Some(rest) = cond.strip_prefix("let ") {
        return rest
            .split_once('=')
            .is_some_and(|(pat, _)| has_word(pat, "Moving") && !pat.contains('|'));
    }
    cond.match_indices("==").any(|(i, _)| {
        let path: String = cond[i + 2..]
            .trim_start()
            .chars()
            .take_while(|&c| is_ident(c) || c == ':')
            .collect();
        path.rsplit("::").next() == Some("Moving")
    })
}

/// How the `motion` gate places the animation at `at`, if a branch it
/// chooses holds it: `Some(true)` in its `Moving` branch (a `match` arm
/// whose pattern names `Moving`, or the `if` branch whose condition is
/// [`condition_is_moving`]), `Some(false)` in any other branch it chooses
/// (`Still`, `_`, a binding, `true`, an `else`). An allow-list: what isn't
/// plainly `Moving` is Reduce Motion's.
fn motion_branch(code: &[char], at: usize) -> Option<bool> {
    let locals = motion_locals(code, at);
    let reads = |c: &[char], a: usize, b: usize| reads_motion(c, a, b, &locals);
    let mut depth = 0i32;
    let mut i = at;
    while i > 0 {
        i -= 1;
        match code[i] {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '{' => {
                if let Some(("match", kw)) = head_keyword(code, i)
                    && reads(code, kw + 5, i)
                {
                    let pat = text(code, arm_start(code, i, at), arm_arrow(code, i, at));
                    let pat = pat.split(" if ").next().unwrap_or("");
                    return Some(has_word(pat, "Moving") && !pat.contains('|'));
                }
                if let Some(("if", kw)) = head_keyword(code, i)
                    && word_before(code, i).0 != "else"
                    && reads(code, kw + 2, i)
                {
                    return Some(condition_is_moving(&text(code, kw + 2, i)));
                }
                if if_chain_reads(code, i, &reads) {
                    // An `else` (or a later `else if`) of a chain the gate
                    // heads.
                    return Some(false);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether the `{` at `open` is a branch of an `if … else` chain whose
/// conditions, up to this branch, `reads` (as [`if_branch_reads`]).
fn if_chain_reads(
    code: &[char],
    open: usize,
    reads: &dyn Fn(&[char], usize, usize) -> bool,
) -> bool {
    let earlier = |at: usize| {
        let mut e = at;
        while e > 0 && code[e - 1].is_whitespace() {
            e -= 1;
        }
        e > 0
            && code[e - 1] == '}'
            && if_chain_reads(code, crate::hig_scan_tests::open_of(code, e - 1), reads)
    };
    let (word, at) = word_before(code, open);
    if word == "else" {
        return earlier(at);
    }
    let Some(("if", kw)) = head_keyword(code, open) else {
        return false;
    };
    if reads(code, kw + 2, open) {
        return true;
    }
    let (word, at) = word_before(code, kw);
    word == "else" && earlier(at)
}

/// Whether the animation at `at` sits in a branch chosen by
/// `reduce_motion()`: inside an `if`/`else` branch whose condition reads
/// it, or a `match` arm whose scrutinee, pattern or guard does.
fn gated(code: &[char], at: usize) -> bool {
    let locals = gate_locals(code, at);
    let mut depth = 0i32;
    let mut i = at;
    while i > 0 {
        i -= 1;
        match code[i] {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '{' if if_branch_reads(code, i, &locals) || match_arm_reads(code, i, at, &locals) => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// The ungated animations that move, resize or repeat.
fn ungated_motion(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for dot in crate::hig_scan_tests::method_calls(code, "with_animation") {
        let open = call_open(code, dot);
        let close = close_of(code, open);
        let calls = methods_in(code, open + 1, close);
        let repeats = calls.iter().any(|m| m == "repeat");
        let mut moves: Vec<&str> = calls
            .iter()
            .map(String::as_str)
            .filter(|m| SPATIAL.contains(m))
            .collect();
        moves.sort_unstable();
        moves.dedup();
        if !(repeats || !moves.is_empty()) {
            continue;
        }
        // The `motion` gate decides where it holds the animation; else a
        // `reduce_motion()` branch must.
        let still = match motion_branch(code, dot) {
            Some(true) => continue,
            Some(false) => true,
            None if gated(code, dot) => continue,
            None => false,
        };
        let what = match (repeats, moves.is_empty()) {
            (true, true) => "repeats, with no Reduce Motion gate".to_string(),
            (true, false) => format!(
                "repeats and moves ({}), with no Reduce Motion gate",
                moves.join(", ")
            ),
            _ => format!("moves ({}), with no Reduce Motion gate", moves.join(", ")),
        };
        let what = if still {
            what.replace(
                "with no Reduce Motion gate",
                "outside the `motion` gate's `Moving` branch",
            )
        } else {
            what
        };
        let mut key: Vec<&str> = repeats.then_some("repeat").into_iter().collect();
        key.extend(moves);
        out.push(Found {
            pos: dot,
            key: key.join("+"),
            what,
        });
    }
    out
}

/// Every moving or repeating animation asks Reduce Motion first. Only macOS
/// reports the setting: on Windows it is never reduced (save under
/// `BLYGGER_REDUCE_MOTION`) until `01:A12`; see the module's note.
#[test]
fn reduce_motion_cuts_every_move_and_repeat_on_macos_never_reduced_on_windows() {
    let hits = scan_crate(ungated_motion);
    Baseline {
        oracle: "the Reduce Motion oracle (01 O3)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: Measure::Count,
    }
    .assert(
        &findings(&hits),
        &format!(
            "With Reduce Motion on, nothing moves, resizes or repeats (HIG motion § \
             Best practices; accessibility § Cognitive). Ask `delight::reduce_motion()` and \
             cut (or fade) when it is on, and lower the line's count in {BASELINE_PATH} (keyed by what moves)."
        ),
    );
}

fn scan(file: &str, src: &str) -> Vec<Hit> {
    hits_in(file, src, ungated_motion)
}

/// `app/chrome.rs`'s status bar as it was on 2026-12-13: the syncing dot
/// pulses forever and the bar shakes on an error, neither asking Reduce
/// Motion.
const OLD_STATUS_BAR: &str = r#"
impl MainView {
    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dot_el = div().size(px(7.)).rounded_full().bg(dot_color);
        let dot_el = if dot == vm::SyncDot::Busy {
            dot_el
                .with_animation(
                    "pulse",
                    Animation::new(Duration::from_millis(1400)).repeat(),
                    |d, t| {
                        let tri = 1.0 - (2.0 * t - 1.0).abs();
                        d.opacity(1.0 - 0.75 * tri)
                    },
                )
                .into_any_element()
        } else {
            self.delight_dot(dot_el, dot_color) // --- delight ---
        };

        if self.shake_gen > 0 {
            bar.with_animation(
                ("shake", self.shake_gen),
                Animation::new(Duration::from_millis(350)),
                |d, t| d.left(px(shake_offset(t))),
            )
            .into_any_element()
        } else {
            bar.into_any_element()
        }
    }
}
"#;

#[test]
fn the_syncing_pulse_and_the_error_shake_are_caught() {
    let hits = scan("app/chrome.rs", OLD_STATUS_BAR);
    let what: Vec<(&str, &str)> = hits
        .iter()
        .map(|h| (h.func.as_str(), h.what.as_str()))
        .collect();
    assert_eq!(
        what,
        [
            ("render_status_bar", "repeats, with no Reduce Motion gate"),
            (
                "render_status_bar",
                "moves (left), with no Reduce Motion gate"
            ),
        ]
    );
    assert_eq!(
        hits.iter().map(|h| h.key.as_str()).collect::<Vec<_>>(),
        ["repeat", "left"]
    );
    // Gating the pulse alone leaves the shake caught: a gate read earlier in
    // the function does not cover an animation outside its branch.
    let pulse_only = OLD_STATUS_BAR.replace(
        "let dot_el = if dot == vm::SyncDot::Busy {",
        "let still = crate::app::delight::reduce_motion();\n        let dot_el = if dot == vm::SyncDot::Busy && !still {",
    );
    let hits = scan("app/chrome.rs", &pulse_only);
    assert_eq!(
        hits.iter().map(|h| h.key.as_str()).collect::<Vec<_>>(),
        ["left"],
        "{hits:?}"
    );
    // Both in gated branches: both pass.
    let both = pulse_only.replace(
        "if self.shake_gen > 0 {",
        "if self.shake_gen > 0 && !still {",
    );
    assert_eq!(scan("app/chrome.rs", &both), vec![]);
}

#[test]
fn a_gate_must_choose_the_branch() {
    let src = r#"
fn early_return() {
    if reduce_motion() { return el; }
    el.with_animation("a", Animation::new(d), |d, t| d.top(px(t)))
}
fn other_branch_of_an_unrelated_if() {
    let still = reduce_motion();
    if ready { el.with_animation("b", Animation::new(d), |d, t| d.mt(px(t))) } else { el }
}
fn else_if_chain() {
    if reduce_motion() { el } else if big { el.with_animation("c", a, |d, t| d.w(px(t))) } else { el }
}
fn match_on_the_gate() {
    match crate::app::delight::reduce_motion() {
        true => el,
        false => el.with_animation("d", a, |d, t| d.h(px(t))),
    }
}
fn guarded_arm() {
    match &settle {
        Some((sid, g)) if sid == id && !reduce_motion() => div().with_animation(("e", g), a, |d, t| d.top(px(t))),
        _ => el,
    }
}
fn unguarded_arm() {
    match &settle {
        Some(x) if !reduce_motion() => el,
        _ => div().with_animation("f", a, |d, t| d.top(px(t))),
    }
}
"#;
    let funcs: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.func).collect();
    assert_eq!(
        funcs,
        [
            "early_return",
            "other_branch_of_an_unrelated_if",
            "unguarded_arm"
        ]
    );
}

#[test]
fn the_notes_slide_is_caught() {
    let src = r#"
impl MainView {
    pub(super) fn render_notes_drawer(&self) -> Option<AnyElement> {
        Some(
            div()
                .w(px(w))
                .with_animation(
                    ElementId::NamedInteger(
                        if closing { "notes-out" } else { "notes-in" }.into(),
                        n.shown,
                    ),
                    Animation::new(Duration::from_millis(SLIDE_MS)).with_easing(ease_out_quint()),
                    move |d, t| {
                        let v = if closing { 1.0 - t } else { t };
                        d.w(px(v * w))
                    },
                )
                .into_any_element(),
        )
    }
}
"#;
    let hits = scan("notes/drawer.rs", src);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].what, "moves (w), with no Reduce Motion gate");
}

#[test]
fn fades_and_gated_moves_pass() {
    // `palette.rs`'s drop-in asks first; `delight.rs`'s crossfade is a fade.
    let src = r#"
fn palette_card() {
    let card = if crate::app::delight::reduce_motion() {
        card.into_any_element()
    } else {
        card.with_animation(
            ("palette-in", gen_),
            Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
            |d, t| d.mt(px(-12.0 * (1.0 - t))).opacity(0.5 + 0.5 * t),
        )
        .into_any_element()
    };
}
fn list_fade() {
    wrap.with_animation(
        ("list-fade", gen_),
        Animation::new(Duration::from_millis(FADE_MS)).with_easing(ease_out_quint()),
        |d, t| d.opacity(t),
    )
}
"#;
    assert_eq!(scan("x.rs", src), vec![]);
}

#[test]
fn a_gate_in_another_function_does_not_count() {
    let src = r#"
fn asks() -> bool { reduce_motion() }
fn moves() {
    el.with_animation("x", Animation::new(d), |d, t| d.mb(px(-8.0 * t)))
}
fn not_a_gate() {
    let still = no_reduce_motion();
    el.with_animation("y", Animation::new(d), |d, t| d.top(px(t)))
}
"#;
    let funcs: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.func).collect();
    assert_eq!(funcs, ["moves", "not_a_gate"]);
}

#[test]
fn the_motion_gate_counts_only_its_moving_branch() {
    let src = r#"
fn gated_by_motion() {
    match crate::app::delight::motion("toast") {
        Motion::Still => el.with_animation("a", a, |d, t| d.opacity(t)).into_any_element(),
        Motion::Moving => el.with_animation("b", a, |d, t| d.opacity(t).mb(px(-8.0 * t))).into_any_element(),
    }
}
fn braced_arms_and_a_turbofish() {
    match delight::motion("shake") {
        delight::Motion::Still => {
            let from = mix::<A, B>(a, b, 0.35);
            bar.with_animation("c", a, move |d, t| d.bg(mix(from, b, t))).into_any_element()
        }
        delight::Motion::Moving => bar.with_animation("d", a, |d, t| d.left(px(t))).into_any_element(),
    }
}
fn a_turbofish_comma_in_the_arm() {
    match motion("x") {
        Motion::Still => el,
        Motion::Moving => wrap::<A, B>(el.with_animation("d2", a, |d, t| d.top(px(t)))),
    }
}
fn nested_in_an_unrelated_if() {
    if busy {
        match motion("sync-pulse") {
            Motion::Still => dot.into_any_element(),
            Motion::Moving => dot.with_animation("e", Animation::new(d).repeat(), |d, t| d.opacity(t)).into_any_element(),
        }
    } else { dot }
}
fn if_moving() {
    if busy && delight::motion("p") == delight::Motion::Moving {
        dot.with_animation("e2", Animation::new(d).repeat(), |d, t| d.opacity(t))
    } else { dot }
}
fn if_let_moving() {
    if let Motion::Moving = motion("q") { el.with_animation("e3", a, |d, t| d.top(px(t))) } else { el }
}
fn a_local_bound_to_the_gate() {
    let m = delight::motion("r");
    match m {
        Motion::Still => el,
        Motion::Moving => el.with_animation("e4", a, |d, t| d.top(px(t))),
    }
}
fn still_arm_that_moves() {
    match motion("sheet") {
        Motion::Still => el.with_animation("f", a, |d, t| d.mt(px(t))).into_any_element(),
        Motion::Moving => el.with_animation("g", a, |d, t| d.mt(px(t))).into_any_element(),
    }
}
fn still_arm_that_repeats() {
    match motion("ring") {
        Motion::Moving => el.into_any_element(),
        Motion::Still => el.with_animation("h", Animation::new(d).repeat(), |d, t| d.opacity(t)).into_any_element(),
    }
}
fn wildcard_arm() {
    match motion("s") {
        Motion::Moving => el,
        _ => el.with_animation("i", a, |d, t| d.top(px(t))),
    }
}
fn binding_arm() {
    match motion("s") {
        m => el.with_animation("j", a, |d, t| d.top(px(t))),
    }
}
fn if_still() {
    if motion("s") == Motion::Still { el.with_animation("k", a, |d, t| d.top(px(t))) } else { el }
}
fn if_let_else() {
    if let Motion::Moving = motion("s") { el } else { el.with_animation("l", a, |d, t| d.top(px(t))) }
}
fn match_on_a_comparison() {
    match motion("s") == Motion::Still {
        true => el.with_animation("m", a, |d, t| d.top(px(t))),
        false => el,
    }
}
fn a_method_named_motion() {
    match self.motion("s") {
        Motion::Moving => el.with_animation("n", a, |d, t| d.top(px(t))),
        _ => el,
    }
}
fn another_modules_motion() {
    match physics::motion("s") {
        Motion::Moving => el.with_animation("o", a, |d, t| d.top(px(t))),
        _ => el,
    }
}
fn not_the_gate() {
    match no_motion("x") {
        _ => el.with_animation("p", a, |d, t| d.top(px(t))),
    }
}
"#;
    let hits = scan("x.rs", src);
    let what: Vec<(&str, &str)> = hits
        .iter()
        .map(|h| (h.func.as_str(), h.what.as_str()))
        .collect();
    let outside = |f: &'static str, m: &str| {
        (
            f,
            format!("{m}, outside the `motion` gate's `Moving` branch"),
        )
    };
    let none = |f: &'static str| (f, "moves (top), with no Reduce Motion gate".to_string());
    let want = [
        outside("still_arm_that_moves", "moves (mt)"),
        outside("still_arm_that_repeats", "repeats"),
        outside("wildcard_arm", "moves (top)"),
        outside("binding_arm", "moves (top)"),
        outside("if_still", "moves (top)"),
        outside("if_let_else", "moves (top)"),
        outside("match_on_a_comparison", "moves (top)"),
        none("a_method_named_motion"),
        none("another_modules_motion"),
        none("not_the_gate"),
    ];
    let want: Vec<(&str, &str)> = want.iter().map(|(f, w)| (*f, w.as_str())).collect();
    assert_eq!(what, want);
}
