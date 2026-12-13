//! What the HIG oracles' source scans share (`a11y_names_tests`,
//! `reduce_motion_tests`, `text_floor_tests`): a violation found in the
//! crate's sources, and the ratchet that holds today's violations as a
//! reviewed baseline that only shrinks.
//!
//! A baseline line is `<path from crates/blyg-app/src> <fn> <count>`: the
//! function holds that many violations, no more and no fewer. One more is a
//! new violation and fails; one fewer is a stale line and fails too, so the
//! change that fixes a site lowers its count (or deletes the line) and the
//! baseline can never grow back unseen. The scanning itself (comment and
//! literal blanking, the `#[cfg(test)] mod` tail, the enclosing `fn`) is
//! `key_handlers_tests`'s.

use std::collections::BTreeMap;

use crate::key_handlers_tests::{crate_sources, enclosing_fns, line_of, prepare};

/// One violation: where, and what the scan saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit {
    pub file: String,
    pub func: String,
    pub line: usize,
    /// What is wrong, for the failure message.
    pub what: String,
}

/// One baseline line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Allowed {
    pub file: String,
    pub func: String,
    pub count: usize,
    /// The line in the baseline file, from 1.
    pub at: usize,
}

pub(crate) fn parse_baseline(text: &str, path: &str) -> Result<Vec<Allowed>, String> {
    let mut out: Vec<Allowed> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = n + 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        let [file, func, count] = words[..] else {
            return Err(format!(
                "{path}:{at}: want `<file> <fn> <count>`, got `{line}`"
            ));
        };
        let count: usize = match count.parse() {
            Ok(c) if c > 0 => c,
            _ => {
                return Err(format!(
                    "{path}:{at}: the count `{count}` is not a number above 0"
                ));
            }
        };
        if out.iter().any(|a| a.file == file && a.func == func) {
            return Err(format!("{path}:{at}: {file} {func} is listed twice"));
        }
        out.push(Allowed {
            file: file.into(),
            func: func.into(),
            count,
            at,
        });
    }
    Ok(out)
}

/// `Ok` when `hits` are exactly what the baseline at `path` allows; else
/// the new violations and the stale lines, ready for a failure message.
pub(crate) fn ratchet(hits: &[Hit], baseline: &str, path: &str) -> Result<(), String> {
    let allowed = parse_baseline(baseline, path)?;
    let mut found: BTreeMap<(&str, &str), Vec<&Hit>> = BTreeMap::new();
    for h in hits {
        found.entry((&h.file, &h.func)).or_default().push(h);
    }
    let allows = |file: &str, func: &str| {
        allowed
            .iter()
            .find(|a| a.file == file && a.func == func)
            .map_or(0, |a| a.count)
    };
    let mut new = Vec::new();
    for ((file, func), hs) in &found {
        let may = allows(file, func);
        if hs.len() > may {
            new.push(format!(
                "  {file} fn {func}: {} found, the baseline allows {may}",
                hs.len()
            ));
            for h in hs {
                new.push(format!("      {file}:{}: {}", h.line, h.what));
            }
        }
    }
    let mut stale = Vec::new();
    for a in &allowed {
        let now = found
            .get(&(a.file.as_str(), a.func.as_str()))
            .map_or(0, Vec::len);
        if now < a.count {
            let fix = if now == 0 {
                "delete the line".to_string()
            } else {
                format!("lower the count to {now}")
            };
            stale.push(format!(
                "  {path}:{}: {} fn {} has {now}, the line says {}: {fix}",
                a.at, a.file, a.func, a.count
            ));
        }
    }
    if new.is_empty() && stale.is_empty() {
        return Ok(());
    }
    let mut msg = String::new();
    if !new.is_empty() {
        msg.push_str(&format!(
            "new violations (not on the baseline {path}):\n{}\n",
            new.join("\n")
        ));
    }
    if !stale.is_empty() {
        msg.push_str(&format!(
            "stale baseline lines (the baseline only shrinks, so a fix lowers its line):\n{}\n",
            stale.join("\n")
        ));
    }
    Err(msg)
}

/// A scan of one prepared source `(original, code)`: the positions of its
/// violations, with what each is.
pub(crate) type Scan = fn(&[char], &[char]) -> Vec<(usize, String)>;

/// Run `scan` (positions of violations in a prepared file, with what each
/// is) over every non-test source of the crate.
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
    let funcs = enclosing_fns(&code, &found.iter().map(|(p, _)| *p).collect::<Vec<_>>());
    found
        .into_iter()
        .zip(funcs)
        .map(|((pos, what), func)| Hit {
            file: file.into(),
            func,
            line: line_of(&code, pos),
            what,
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

#[test]
fn the_ratchet_wants_counts_exactly() {
    let hit = |func: &str, line| Hit {
        file: "a.rs".into(),
        func: func.into(),
        line,
        what: "x".into(),
    };
    let hits = [hit("f", 1), hit("f", 2), hit("g", 3)];
    assert_eq!(ratchet(&hits, "a.rs f 2\na.rs g 1\n", "b.txt"), Ok(()));
    // One more than allowed: new.
    let e = ratchet(&hits, "a.rs f 1\na.rs g 1\n", "b.txt").unwrap_err();
    assert!(
        e.contains("a.rs fn f: 2 found, the baseline allows 1"),
        "{e}"
    );
    // Unlisted: new.
    let e = ratchet(&hits, "a.rs f 2\n", "b.txt").unwrap_err();
    assert!(
        e.contains("a.rs fn g: 1 found, the baseline allows 0"),
        "{e}"
    );
    // Fewer than listed, or none: stale.
    let e = ratchet(&hits, "a.rs f 3\na.rs g 1\na.rs h 1\n", "b.txt").unwrap_err();
    assert!(
        e.contains("b.txt:1: a.rs fn f has 2, the line says 3: lower the count to 2"),
        "{e}"
    );
    assert!(
        e.contains("b.txt:3: a.rs fn h has 0, the line says 1: delete the line"),
        "{e}"
    );
}

#[test]
fn the_baseline_format_is_checked() {
    for (text, want) in [
        ("a.rs f\n", "want `<file> <fn> <count>`"),
        ("a.rs f 0\n", "not a number above 0"),
        ("a.rs f x\n", "not a number above 0"),
        ("a.rs f 1\na.rs f 2\n", "listed twice"),
    ] {
        let e = parse_baseline(text, "b.txt").unwrap_err();
        assert!(e.contains(want), "{text:?}: {e}");
    }
    assert_eq!(
        parse_baseline("# note\n\na.rs f 2\n", "b.txt").map(|v| v.len()),
        Ok(1)
    );
}
