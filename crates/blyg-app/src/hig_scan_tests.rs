//! What the HIG oracles' source scans share (`a11y_names_tests`,
//! `reduce_motion_tests`, `type_scale_tests`): a violation found in the
//! crate's sources, and how it becomes a finding for the shared ratchet
//! (`hig_ratchet_tests`).
//!
//! A finding's key is `<path from crates/blyg-app/src> <fn>`, or, for a scan
//! whose violations carry a key (the size, the animated property),
//! `<path> <fn> <key>`; the ratchet counts the findings of each key
//! (`Measure::Count`), so a baseline line is `<key> | <count>`: the
//! function holds that many such violations, no more and no fewer. One more
//! is worse and fails; one fewer fails until the line is lowered, so the
//! baseline can never grow back unseen. The key keeps a fix and a new
//! violation of another kind in one function from passing as a swap. The
//! scanning itself (comment and literal blanking, the `#[cfg(test)] mod`
//! tail, the enclosing `fn`) is `key_handlers_tests`'s.

use crate::hig_ratchet_tests::Finding;
use crate::key_handlers_tests::{crate_sources, enclosing_fns, line_of, prepare};

/// One violation: where, and what the scan saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit {
    pub file: String,
    pub func: String,
    /// The baseline key: one word (empty for a scan without keys).
    pub key: String,
    pub line: usize,
    /// What is wrong, for the failure message.
    pub what: String,
}

/// What a scan reports for one site: its position in the prepared source,
/// its baseline key (one word, or empty) and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub pos: usize,
    pub key: String,
    pub what: String,
}

/// The hits as the ratchet's findings, keyed `<file> <fn>` or
/// `<file> <fn> <key>`, each noting its line and what is wrong, for a
/// baseline measured by `Measure::Count`.
pub(crate) fn findings(hits: &[Hit]) -> Vec<Finding> {
    hits.iter()
        .map(|h| {
            let key = if h.key.is_empty() {
                format!("{} {}", h.file, h.func)
            } else {
                format!("{} {} {}", h.file, h.func, h.key)
            };
            Finding::key(key).noted(format!("{}:{}: {}", h.file, h.line, h.what))
        })
        .collect()
}

/// A scan of one prepared source `(original, code)`.
pub(crate) type Scan = fn(&[char], &[char]) -> Vec<Found>;

/// Run `scan` over every non-test source of the crate.
pub(crate) fn scan_crate(scan: Scan) -> Vec<Hit> {
    crate_sources()
        .iter()
        .flat_map(|(file, src)| hits_in(file, src, scan))
        .collect()
}

/// The hits `scan` finds in one source, `src`, called `file`.
pub(crate) fn hits_in(file: &str, src: &str, scan: Scan) -> Vec<Hit> {
    let (orig, code) = prepare(src);
    let found = scan(&orig, &code);
    let funcs = enclosing_fns(&code, &found.iter().map(|f| f.pos).collect::<Vec<_>>());
    found
        .into_iter()
        .zip(funcs)
        .map(|(f, func)| Hit {
            file: file.into(),
            func,
            key: f.key,
            line: line_of(&code, f.pos),
            what: f.what,
        })
        .collect()
}

/// The `)`, `]` or `}` that closes the bracket at `open` (the end if none).
pub(crate) fn close_of(code: &[char], open: usize) -> usize {
    let mut depth = 0i32;
    for (i, &c) in code.iter().enumerate().skip(open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// The bracket that `code[close]` closes (0 if none).
pub(crate) fn open_of(code: &[char], close: usize) -> usize {
    let mut depth = 0i32;
    let mut i = close + 1;
    while i > 0 {
        i -= 1;
        match code[i] {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    0
}

/// Positions of `.name(` in `code` (the `.`), `name` whole.
pub(crate) fn method_calls(code: &[char], name: &str) -> Vec<usize> {
    let pat: Vec<char> = format!(".{name}").chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + pat.len() <= code.len() {
        if code[i..i + pat.len()] == pat[..] {
            let mut j = i + pat.len();
            let whole = code
                .get(j)
                .is_none_or(|&c| !crate::key_handlers_tests::is_ident(c));
            while j < code.len() && code[j].is_whitespace() {
                j += 1;
            }
            if whole && code.get(j) == Some(&'(') {
                out.push(i);
            }
        }
        i += 1;
    }
    out
}

/// The `(` of the call whose `.` is at `dot` (the call's name follows it).
pub(crate) fn call_open(code: &[char], dot: usize) -> usize {
    (dot..code.len())
        .find(|&i| code[i] == '(')
        .unwrap_or(code.len())
}
