//! What the HIG oracles' source scans share (`a11y_names_tests`,
//! `reduce_motion_tests`, `text_floor_tests`): a violation found in the
//! crate's sources, and the ratchet that holds today's violations as a
//! reviewed baseline that only shrinks.
//!
//! A baseline line is `<path from crates/blyg-app/src> <fn> <count>`, or,
//! for a scan whose violations carry a key (the size, the animated
//! property), `<path> <fn> <key> <count>`: the function holds that many such
//! violations, no more and no fewer. One more is a new violation and fails;
//! one fewer is a stale line and fails too, so the change that fixes a site
//! lowers its count (or deletes the line) and the baseline can never grow
//! back unseen. The key keeps a fix and a new violation of another kind in
//! one function from passing as a swap. The scanning itself (comment and
//! literal blanking, the `#[cfg(test)] mod` tail, the enclosing `fn`) is
//! `key_handlers_tests`'s.

use std::collections::BTreeMap;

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

/// One baseline line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Allowed {
    pub file: String,
    pub func: String,
    pub key: String,
    pub count: usize,
    /// The line in the baseline file, from 1.
    pub at: usize,
}

/// Parse a baseline; `keyed` baselines have the key word before the count.
pub(crate) fn parse_baseline(text: &str, path: &str, keyed: bool) -> Result<Vec<Allowed>, String> {
    let mut out: Vec<Allowed> = Vec::new();
    let form = if keyed {
        "<file> <fn> <key> <count>"
    } else {
        "<file> <fn> <count>"
    };
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = n + 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        let (file, func, key, count) = match (keyed, &words[..]) {
            (false, [file, func, count]) => (*file, *func, "", *count),
            (true, [file, func, key, count]) => (*file, *func, *key, *count),
            _ => return Err(format!("{path}:{at}: want `{form}`, got `{line}`")),
        };
        let count: usize = match count.parse() {
            Ok(c) if c > 0 => c,
            _ => {
                return Err(format!(
                    "{path}:{at}: the count `{count}` is not a number above 0"
                ));
            }
        };
        if out
            .iter()
            .any(|a| a.file == file && a.func == func && a.key == key)
        {
            return Err(format!("{path}:{at}: {file} {func} {key} is listed twice"));
        }
        out.push(Allowed {
            file: file.into(),
            func: func.into(),
            key: key.into(),
            count,
            at,
        });
    }
    Ok(out)
}

/// `Ok` when `hits` are exactly what the baseline at `path` allows; else
/// the new violations and the stale lines, ready for a failure message.
/// The baseline is keyed when the hits carry keys.
pub(crate) fn ratchet(hits: &[Hit], baseline: &str, path: &str, keyed: bool) -> Result<(), String> {
    let allowed = parse_baseline(baseline, path, keyed)?;
    let mut found: BTreeMap<(&str, &str, &str), Vec<&Hit>> = BTreeMap::new();
    for h in hits {
        found.entry((&h.file, &h.func, &h.key)).or_default().push(h);
    }
    let allows = |file: &str, func: &str, key: &str| {
        allowed
            .iter()
            .find(|a| a.file == file && a.func == func && a.key == key)
            .map_or(0, |a| a.count)
    };
    let shown = |key: &str| {
        if key.is_empty() {
            String::new()
        } else {
            format!(" [{key}]")
        }
    };
    let mut new = Vec::new();
    for ((file, func, key), hs) in &found {
        let may = allows(file, func, key);
        if hs.len() > may {
            new.push(format!(
                "  {file} fn {func}{}: {} found, the baseline allows {may}",
                shown(key),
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
            .get(&(a.file.as_str(), a.func.as_str(), a.key.as_str()))
            .map_or(0, Vec::len);
        if now < a.count {
            let fix = if now == 0 {
                "delete the line".to_string()
            } else {
                format!("lower the count to {now}")
            };
            stale.push(format!(
                "  {path}:{}: {} fn {}{} has {now}, the line says {}: {fix}",
                a.at,
                a.file,
                a.func,
                shown(&a.key),
                a.count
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

#[test]
fn the_ratchet_wants_counts_exactly() {
    let hit = |func: &str, line| Hit {
        file: "a.rs".into(),
        func: func.into(),
        key: String::new(),
        line,
        what: "x".into(),
    };
    let hits = [hit("f", 1), hit("f", 2), hit("g", 3)];
    let r = |b: &str| ratchet(&hits, b, "b.txt", false);
    assert_eq!(r("a.rs f 2\na.rs g 1\n"), Ok(()));
    // One more than allowed: new.
    let e = r("a.rs f 1\na.rs g 1\n").unwrap_err();
    assert!(
        e.contains("a.rs fn f: 2 found, the baseline allows 1"),
        "{e}"
    );
    // Unlisted: new.
    let e = r("a.rs f 2\n").unwrap_err();
    assert!(
        e.contains("a.rs fn g: 1 found, the baseline allows 0"),
        "{e}"
    );
    // Fewer than listed, or none: stale.
    let e = r("a.rs f 3\na.rs g 1\na.rs h 1\n").unwrap_err();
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
fn a_keyed_ratchet_refuses_a_fix_swapped_for_a_new_violation() {
    let hit = |key: &str| Hit {
        file: "a.rs".into(),
        func: "f".into(),
        key: key.into(),
        line: 1,
        what: "x".into(),
    };
    // The baseline allowed one 8.5; the 8.5 was fixed and a 9 came in.
    let e = ratchet(&[hit("9")], "a.rs f 8.5 1\n", "b.txt", true).unwrap_err();
    assert!(
        e.contains("a.rs fn f [9]: 1 found, the baseline allows 0"),
        "{e}"
    );
    assert!(
        e.contains("a.rs fn f [8.5] has 0, the line says 1: delete the line"),
        "{e}"
    );
    assert_eq!(
        ratchet(&[hit("8.5")], "a.rs f 8.5 1\n", "b.txt", true),
        Ok(())
    );
}

#[test]
fn the_baseline_format_is_checked() {
    for (text, keyed, want) in [
        ("a.rs f\n", false, "want `<file> <fn> <count>`"),
        ("a.rs f 1\n", true, "want `<file> <fn> <key> <count>`"),
        ("a.rs f k 1\n", false, "want `<file> <fn> <count>`"),
        ("a.rs f 0\n", false, "not a number above 0"),
        ("a.rs f x\n", false, "not a number above 0"),
        ("a.rs f 1\na.rs f 2\n", false, "listed twice"),
        ("a.rs f k 1\na.rs f k 2\n", true, "listed twice"),
    ] {
        let e = parse_baseline(text, "b.txt", keyed).unwrap_err();
        assert!(e.contains(want), "{text:?}: {e}");
    }
    assert_eq!(
        parse_baseline("# note\n\na.rs f 2\n", "b.txt", false).map(|v| v.len()),
        Ok(1)
    );
    assert_eq!(
        parse_baseline("a.rs f k 2\na.rs f j 1\n", "b.txt", true).map(|v| v.len()),
        Ok(2)
    );
}
