//! The wording pass (`scripts/check.sh wording`, CI's macOS step
//! "Test (Windows wording)") runs blyg-app's tests with every UI string
//! spelled as Windows shows it (`Ctrl+B`, not `⌘B`), so a test expecting Mac
//! glyphs fails on a Mac too.
//!
//! It no longer runs the whole suite. A test that runs on both platforms
//! already gets Windows' wording from the `windows` job, which runs the same
//! `cargo test` natively (`Platform::spelling()` is `HERE` there), beside the
//! macOS job and minutes earlier. What only this pass can check is the text
//! of a test Windows never runs: the updater's notices, say, which a Windows
//! user sees (`update::disabled_reason`'s notify-only path) but whose tests
//! drive `ditto`, `plutil` and `codesign` and so are
//! `#[cfg(target_os = "macos")]`. Running 1302 tests to cover 30 of them cost
//! the `check` job the same 220s twice over.
//!
//! So the pass names its tests on the command line, as CI's timing job names
//! `timing_…`, and this scan keeps that selection honest. It walks blyg-app's
//! module tree from `src/main.rs` and from each file in `tests/`, works out
//! which `#[test]`s macOS compiles and Windows doesn't, and fails when one of
//! them isn't matched by a filter in the `wording` command — or when a filter
//! matches none of them any more, which would mean the pass is running
//! something other than what it was kept for.
//!
//! The question it asks of a test is how it is gated, not what it asserts.
//! Asking what it asserts would mean a list of the calls that produce
//! respelled text (`keymap::hint`, `hint_owned`, `Text::get`, a `concat!` of
//! them, whatever comes next) — and the text a test checks is usually built
//! inside the code under test, not written in the test, so such a list would
//! be wrong from the start and would fail open when it went stale. Gating is
//! a property of the test itself, and the cost of reading it coarsely is one
//! filter and a few milliseconds for a macOS-only test with no text in it.
//! Nor can the rule ask for the impossible: the pass is a macOS build with
//! the Windows *spelling* forced at runtime, so a `cfg(target_os =
//! "windows")` arm isn't compiled there at all — and a test in one has
//! `mac: Some(false)`, which this scan never asks a filter for. That arm is
//! the `windows` job's, and only its.
//!
//! What the scan can't read, it says rather than guesses: a `#[cfg]` it
//! doesn't know, a module file that isn't there, a source file no `mod`
//! declaration reaches, a `macro_rules!` that writes tests where the platform
//! is in play. Guessing "runs on Windows" would drop a test out of the pass
//! silently; guessing the other way would ask for a filter nobody can write.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::timing_scan::{close_of, code_only, crates_dir, is_ident, line_of};

/// The one platform pair the question is about: the macOS runner the wording
/// pass uses, and the Windows runner that covers everything else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Os {
    Mac,
    Windows,
}

/// Whether `pred` (what's inside a `#[cfg(…)]`) holds for `os` in a test
/// build. `None` when the scan doesn't know the predicate.
fn holds(pred: &str, os: Os) -> Option<bool> {
    let p = pred.trim();
    let open = p.find('(').filter(|_| p.ends_with(')'));
    let inner = |i: usize| &p[i + 1..p.len() - 1];
    match (open.map(|i| p[..i].trim()), open) {
        (Some("all"), Some(i)) => {
            let v = parts(inner(i), os);
            if v.contains(&Some(false)) {
                Some(false)
            } else if v.iter().all(|x| *x == Some(true)) {
                Some(true)
            } else {
                None
            }
        }
        (Some("any"), Some(i)) => {
            let v = parts(inner(i), os);
            if v.contains(&Some(true)) {
                Some(true)
            } else if v.iter().all(|x| *x == Some(false)) {
                Some(false)
            } else {
                None
            }
        }
        (Some("not"), Some(i)) => holds(inner(i), os).map(|b| !b),
        (Some(_), Some(_)) => None,
        _ => atom(p, os),
    }
}

fn parts(args: &str, os: Os) -> Vec<Option<bool>> {
    split_args(args).iter().map(|a| holds(a, os)).collect()
}

/// One `#[cfg]` predicate with no arguments of its own.
fn atom(a: &str, os: Os) -> Option<bool> {
    let win = os == Os::Windows;
    if let Some((k, v)) = a.split_once('=') {
        let v = v.trim().trim_matches('"');
        return match k.trim() {
            "target_os" => Some(v == if win { "windows" } else { "macos" }),
            "target_family" => Some(v == if win { "windows" } else { "unix" }),
            _ => None,
        };
    }
    match a {
        // Both jobs run `cargo test`, which is a debug test build.
        "test" | "debug_assertions" => Some(true),
        "windows" => Some(win),
        "unix" => Some(!win),
        _ => None,
    }
}

/// `args` split on the commas outside brackets.
fn split_args(args: &str) -> Vec<&str> {
    let b = args.as_bytes();
    let (mut depth, mut from, mut out) = (0i32, 0, Vec::new());
    for i in 0..b.len() {
        match b[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(args[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    let last = args[from..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// Whether `cfgs` all hold for `os`, so a test under them is compiled there.
fn runs(cfgs: &[String], os: Os) -> Option<bool> {
    let mut all = Some(true);
    for c in cfgs {
        match holds(c, os) {
            Some(false) => return Some(false),
            Some(true) => {}
            None => all = None,
        }
    }
    all
}

/// A `#[test]` function one file declares.
#[derive(Debug, PartialEq, Eq)]
struct Test {
    /// Its path inside this file's own module (inline modules, then the
    /// function): `tests::glyphs_and_listing`.
    name: String,
    line: usize,
    /// The `#[cfg]` predicates it is compiled under, outermost first.
    cfgs: Vec<String>,
    /// `#[ignore …]`: it runs in neither pass, so neither has to name it.
    ignored: bool,
}

/// A `mod x;` declaration, which brings another file in.
#[derive(Debug, PartialEq, Eq)]
struct Mod {
    name: String,
    /// The inline modules it sits in, outermost first.
    inline: Vec<String>,
    /// `#[path = "…"]`, when it names its file itself.
    path: Option<String>,
    cfgs: Vec<String>,
    line: usize,
}

/// What one file declares.
#[derive(Debug, Default, PartialEq, Eq)]
struct Scan {
    tests: Vec<Test>,
    mods: Vec<Mod>,
    /// `line: what`, for anything in the file the scan can't read.
    problems: Vec<(usize, String)>,
}

/// The `#[test]`s and `mod x;` declarations of one file, under the `#[cfg]`s
/// its own `mod` declaration put on it (`inherited`, which every `cfgs` the
/// scan returns already carries).
///
/// Items are read at the top level of each module body, and through an item
/// macro's brackets (`proptest! { #[test] fn … }` writes its tests in place).
/// A `macro_rules!` that writes tests of its own is another matter: the scan
/// can't name what `fn $tour` expands to, so it checks that the platform
/// isn't in play around it and says so when it is.
fn scan_file(src: &str, inherited: &[String]) -> Scan {
    let code = code_only(src);
    let mut out = Scan::default();
    let mut factories = Vec::new();
    walk(
        src,
        &code,
        (0, code.len()),
        &[],
        inherited,
        &mut factories,
        &mut out,
    );
    out
}

/// One module body (or item-macro body) of a file.
fn walk(
    src: &str,
    code: &str,
    span: (usize, usize),
    inline: &[String],
    cfgs: &[String],
    factories: &mut Vec<String>,
    out: &mut Scan,
) {
    let b = code.as_bytes();
    let (from, to) = span;
    let mut depth = 0i32;
    let mut i = from;
    while i < to {
        let c = b[i];
        if matches!(c, b'{' | b'(' | b'[') {
            depth += 1;
            i += 1;
            continue;
        }
        if matches!(c, b'}' | b')' | b']') {
            depth -= 1;
            i += 1;
            continue;
        }
        if depth != 0 || !is_ident(c) || c.is_ascii_digit() || (i > from && is_ident(b[i - 1])) {
            i += 1;
            continue;
        }
        let mut e = i;
        while e < to && is_ident(b[e]) {
            e += 1;
        }
        let word = &code[i..e];
        let mut after = e;
        while after < to && b[after].is_ascii_whitespace() {
            after += 1;
        }
        let (attrs, start) = attrs_before(code, i, from);
        let mut mine: Vec<String> = cfgs.to_vec();
        let (mut is_test, mut ignored, mut path) = (false, false, None);
        for &(s, t) in &attrs {
            let inner = src[s..t]
                .trim()
                .trim_start_matches('#')
                .trim_start_matches('!')
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim();
            if let Some(rest) = inner.strip_prefix("cfg(") {
                // Exactly the one `)` that closes `cfg(`: `all(…))` keeps its own.
                mine.push(rest.strip_suffix(')').unwrap_or(rest).trim().to_string());
            } else if inner.starts_with("ignore") {
                ignored = true;
            } else if inner.rsplit("::").next() == Some("test") {
                // `#[test]`, and `#[gpui_kit::test]` (most of blyg-app's).
                is_test = true;
            } else if let Some(rest) = inner.strip_prefix("path") {
                path = Some(
                    rest.trim()
                        .trim_start_matches('=')
                        .trim()
                        .trim_matches('"')
                        .to_string(),
                );
            }
        }
        // `macro_rules! name { … }`: remembered when its body writes tests,
        // and skipped (its tests are named at the invocation, not here).
        if word == "macro_rules" && b.get(after) == Some(&b'!') {
            let name: String = code[after + 1..]
                .trim_start()
                .chars()
                .take_while(|c| is_ident(*c as u8))
                .collect();
            if let Some(open) = (after..to).find(|&j| b[j] == b'{') {
                let end = close_of(b, open);
                let body = &src[open..end.min(src.len())];
                if writes_tests(body) {
                    factories.push(name);
                    if body.contains("target_os") {
                        out.problems.push((
                            line_of(code, start),
                            "a macro_rules! that writes tests and names target_os: the scan \
                             can't tell which of its tests Windows compiles. Gate the \
                             invocation instead, or write the tests out"
                                .to_string(),
                        ));
                    }
                }
                i = end;
                continue;
            }
        }
        // An item macro: its body is written where it stands.
        if b.get(after) == Some(&b'!') {
            let mut open = after + 1;
            while open < to && b[open].is_ascii_whitespace() {
                open += 1;
            }
            if matches!(b.get(open), Some(b'{') | Some(b'(') | Some(b'[')) {
                let end = close_of(b, open);
                if factories.contains(&word.to_string()) && runs(&mine, Os::Windows) != Some(true) {
                    out.problems.push((
                        line_of(code, start),
                        format!(
                            "`{word}!` writes tests and Windows may not compile them \
                             ({}): the scan can't name them, so the wording pass can't \
                             either. Write them out, or invoke it on both platforms",
                            mine.join(" + ")
                        ),
                    ));
                }
                walk(src, code, (open + 1, end - 1), inline, cfgs, factories, out);
                i = end;
                continue;
            }
        }
        match word {
            "mod" => {
                let leaf: String = code[after..]
                    .chars()
                    .take_while(|c| is_ident(*c as u8))
                    .collect();
                let mut j = after + leaf.len();
                while j < to && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&b'{') {
                    let end = close_of(b, j);
                    let mut deeper: Vec<String> = inline.to_vec();
                    deeper.push(leaf);
                    walk(src, code, (j + 1, end - 1), &deeper, &mine, factories, out);
                    i = end;
                } else {
                    out.mods.push(Mod {
                        name: leaf,
                        inline: inline.to_vec(),
                        path,
                        cfgs: mine,
                        line: line_of(code, start),
                    });
                    i = j + 1;
                }
            }
            "fn" if is_test => {
                let leaf: String = code[after..]
                    .chars()
                    .take_while(|c| is_ident(*c as u8))
                    .collect();
                let mut parts: Vec<&str> = inline.iter().map(String::as_str).collect();
                parts.push(&leaf);
                out.tests.push(Test {
                    name: parts.join("::"),
                    line: line_of(code, start),
                    cfgs: mine,
                    ignored,
                });
                i = e;
            }
            _ => i = e,
        }
    }
}

/// Whether a `macro_rules!` body carries a test attribute, so expanding it
/// adds tests.
fn writes_tests(body: &str) -> bool {
    body.contains("[test]") || body.contains("::test]")
}

/// The run of attributes just before the item keyword at `at`, outermost
/// first, and where that run starts (the item's first line).
fn attrs_before(code: &str, at: usize, limit: usize) -> (Vec<(usize, usize)>, usize) {
    let b = code.as_bytes();
    let mut i = at;
    let mut out: Vec<(usize, usize)> = Vec::new();
    loop {
        while i > limit && b[i - 1].is_ascii_whitespace() {
            i -= 1;
        }
        if i <= limit {
            break;
        }
        // `pub(crate)` and the like, between the attributes and the keyword.
        if b[i - 1] == b')' {
            let open = back_match(b, i - 1, limit);
            let mut s = open;
            while s > limit && is_ident(b[s - 1]) {
                s -= 1;
            }
            if &code[s..open] == "pub" {
                i = s;
                continue;
            }
            break;
        }
        if is_ident(b[i - 1]) {
            let mut s = i;
            while s > limit && is_ident(b[s - 1]) {
                s -= 1;
            }
            if matches!(
                &code[s..i],
                "pub" | "async" | "unsafe" | "const" | "extern" | "default"
            ) {
                i = s;
                continue;
            }
            break;
        }
        if b[i - 1] == b']' {
            let open = back_match(b, i - 1, limit);
            if open > limit && b[open - 1] == b'#' {
                let start = if open > limit + 1 && b[open - 2] == b'!' {
                    open - 2
                } else {
                    open - 1
                };
                out.push((start, i));
                i = start;
                continue;
            }
            break;
        }
        break;
    }
    out.reverse();
    let start = out.first().map_or(at, |(s, _)| *s);
    (out, start)
}

/// The bracket that opens the one at `close`, searching backwards.
fn back_match(b: &[u8], close: usize, limit: usize) -> usize {
    let mut depth = 0i32;
    let mut i = close;
    loop {
        match b[i] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        if i == limit {
            return limit;
        }
        i -= 1;
    }
}

/// A `#[test]` the module tree reaches: the name libtest prints, where it is,
/// and whether each platform compiles it (`None`: the scan can't say).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Resolved {
    name: String,
    at: String,
    ignored: bool,
    mac: Option<bool>,
    windows: Option<bool>,
}

/// One file waiting to be read, at the module path it was declared under.
struct Job {
    file: PathBuf,
    modpath: String,
    cfgs: Vec<String>,
    /// Who declared it, for the message when the file isn't there.
    from: String,
}

/// `p` with `.` and `..` resolved, so the two ways of naming one file
/// compare equal (`src/reading/../contacts/mod.rs` is `src/contacts/mod.rs`).
fn normalized(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Every `#[test]` of one test target (a root file and the modules it
/// reaches), every file reached, and any module file that isn't there.
fn target_tests(crate_dir: &Path, entry: &Path) -> (Vec<Resolved>, Vec<PathBuf>, Vec<String>) {
    let base = normalized(crate_dir);
    let rel = |p: &Path| {
        let p = normalized(p);
        p.strip_prefix(&base)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let mut jobs = vec![Job {
        file: entry.to_path_buf(),
        modpath: String::new(),
        cfgs: Vec::new(),
        from: String::new(),
    }];
    let (mut found, mut seen, mut problems) = (Vec::new(), Vec::new(), Vec::new());
    while let Some(job) = jobs.pop() {
        if !job.file.is_file() {
            problems.push(format!(
                "{}: declares a module whose file isn't there ({})",
                job.from,
                rel(&job.file)
            ));
            continue;
        }
        seen.push(normalized(&job.file));
        let src = std::fs::read_to_string(&job.file).unwrap();
        let scan = scan_file(&src, &job.cfgs);
        let under = |inline: &[String], leaf: &str| {
            let mut parts: Vec<&str> = Vec::new();
            if !job.modpath.is_empty() {
                parts.push(&job.modpath);
            }
            parts.extend(inline.iter().map(String::as_str));
            parts.push(leaf);
            parts.join("::")
        };
        for (line, what) in &scan.problems {
            problems.push(format!("{}:{line}: {what}", rel(&job.file)));
        }
        for t in &scan.tests {
            found.push(Resolved {
                name: under(&[], &t.name),
                at: format!("{}:{}", rel(&job.file), t.line),
                ignored: t.ignored,
                mac: runs(&t.cfgs, Os::Mac),
                windows: runs(&t.cfgs, Os::Windows),
            });
        }
        // Where a plain `mod x;` looks for its file, and where a `#[path]`
        // does (the directory this file is in, either way plus the inline
        // modules the declaration sits in).
        let dir = job.file.parent().unwrap();
        let stem = job.file.file_stem().unwrap().to_string_lossy().to_string();
        let mod_dir = if stem == "mod" || job.modpath.is_empty() {
            dir.to_path_buf()
        } else {
            dir.join(&stem)
        };
        for m in &scan.mods {
            let inline: PathBuf = m.inline.iter().collect();
            let file = match &m.path {
                Some(p) => dir.join(&inline).join(p),
                None => {
                    let base = mod_dir.join(&inline);
                    let flat = base.join(format!("{}.rs", m.name));
                    if flat.is_file() {
                        flat
                    } else {
                        base.join(&m.name).join("mod.rs")
                    }
                }
            };
            jobs.push(Job {
                file,
                modpath: under(&m.inline, &m.name),
                cfgs: m.cfgs.clone(),
                from: format!("{}:{}", rel(&job.file), m.line),
            });
        }
    }
    (found, seen, problems)
}

/// blyg-app's test targets: the binary (rooted at `src/main.rs`) and one per
/// file in `tests/`.
fn entries(crate_dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![crate_dir.join("src/main.rs")];
    let mut tests: Vec<PathBuf> = std::fs::read_dir(crate_dir.join("tests"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    tests.sort();
    out.extend(tests);
    out
}

/// Every `.rs` file under `crate_dir/src` and `crate_dir/tests`.
fn all_files(crate_dir: &Path) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let mut dirs = vec![crate_dir.join("src"), crate_dir.join("tests")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.insert(normalized(&p));
            }
        }
    }
    out
}

/// Every `#[test]` of blyg-app's test targets, and anything the scan couldn't
/// read.
fn every_test(crate_dir: &Path) -> (Vec<Resolved>, Vec<String>) {
    let (mut found, mut problems, mut seen) = (Vec::new(), Vec::new(), BTreeSet::new());
    for entry in entries(crate_dir) {
        let (tests, files, trouble) = target_tests(crate_dir, &entry);
        found.extend(tests);
        seen.extend(files);
        problems.extend(trouble);
    }
    let base = normalized(crate_dir);
    for f in all_files(crate_dir).difference(&seen) {
        problems.push(format!(
            "{}: no `mod` declaration reaches this file, so either the scan has a hole \
             in it or nothing compiles the file",
            f.strip_prefix(&base).unwrap_or(f).to_string_lossy()
        ));
    }
    found.sort();
    (found, problems)
}

/// blyg-app's tests that macOS compiles and Windows doesn't: what the wording
/// pass alone can check. An `#[ignore]`d test runs in neither pass, so
/// neither has to name it.
fn mac_only(crate_dir: &Path) -> (Vec<Resolved>, Vec<String>) {
    let (all, mut problems) = every_test(crate_dir);
    let mut found = Vec::new();
    for t in all {
        match (t.mac, t.windows) {
            (Some(true), Some(false)) if !t.ignored => found.push(t),
            (Some(_), Some(_)) => {}
            _ => problems.push(format!(
                "{}: a #[cfg] this scan can't read around `{}`: teach `atom` in \
                 crates/blyg-core/tests/it/wording_scan.rs what it means",
                t.at, t.name
            )),
        }
    }
    (found, problems)
}

fn app_dir() -> PathBuf {
    crates_dir().join("blyg-app")
}

/// What `scripts/check.sh`'s `wording` step runs: its command lines, with
/// backslash continuations joined.
fn wording_commands(script: &str) -> Vec<String> {
    let (mut joined, mut pending) = (Vec::new(), String::new());
    for line in script.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        if let Some(head) = l.strip_suffix('\\') {
            pending.push_str(head);
            pending.push(' ');
            continue;
        }
        joined.push(format!("{pending}{l}"));
        pending.clear();
    }
    joined
        .into_iter()
        .filter(|l| l.contains("BLYGGER_TEST_SPELLING=windows"))
        .collect()
}

/// The test-name filters a `cargo test … -- a b c` command passes libtest.
fn filters(command: &str) -> Vec<&str> {
    match command.split_once(" -- ") {
        Some((_, rest)) => rest
            .split_whitespace()
            .filter(|w| !w.starts_with('-') && *w != ";;")
            .collect(),
        None => Vec::new(),
    }
}

/// Every test the Windows job can't run has to be in the wording pass, and
/// every filter the pass carries has to still name one. Dropping a filter, or
/// moving such a test out of the module a filter names, fails here rather
/// than quietly taking the only Windows-wording check off its text.
#[test]
fn the_wording_pass_runs_every_test_windows_never_does() {
    let (found, problems) = mac_only(&app_dir());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(
        !found.is_empty(),
        "no blyg-app test is macOS-only any more, so the wording pass has nothing left \
         to cover: retire it and this scan together"
    );
    let script = std::fs::read_to_string(crates_dir().join("../scripts/check.sh")).unwrap();
    let commands = wording_commands(&script);
    assert!(
        !commands.is_empty(),
        "scripts/check.sh runs nothing with BLYGGER_TEST_SPELLING=windows, and that pass \
         is the only place the Windows spelling of a test Windows never runs is read \
         ({} such tests)",
        found.len()
    );
    let mut bad = Vec::new();
    for command in &commands {
        let filters = filters(command);
        assert!(
            !filters.is_empty(),
            "the wording command names no tests, so it runs blyg-app's whole suite again \
             — the 220s the `windows` job already spends on the same tests:\n{command}"
        );
        for t in &found {
            if !filters.iter().any(|f| t.name.contains(f)) {
                bad.push(format!("  {} ({})", t.name, t.at));
            }
        }
        for f in &filters {
            if !found.iter().any(|t| t.name.contains(f)) {
                bad.push(format!(
                    "  the filter `{f}` names no macOS-only test any more; drop it"
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "A blyg-app test Windows never runs is the only place the Windows spelling of \
         its text is ever read, and `scripts/check.sh wording` is the only run that \
         reads it. Add the test's module path to that command's filters, or put the \
         test in a module a filter already names:\n{}\n\nThe pass runs:\n{}",
        bad.join("\n"),
        commands.join("\n")
    );
}

/// The walk names tests as libtest does. Checked once against the real
/// thing: `cargo test -p blyg-app -- --list` printed 1332 names on macOS, and
/// the walk's 1315 were those names exactly, less `windows_keys_use_ctrl`
/// (which it has as Windows-only, so macOS doesn't list it) and the 18 that
/// `per_tour!` writes from `$tour`. That macro is the reason
/// `a_macro_that_writes_tests_where_the_platform_matters_is_refused` exists:
/// the names the walk can't read, it refuses to let the platform near.
#[test]
fn the_scan_reads_the_gates_it_has_to_read() {
    let src = r##"
#[cfg(test)]
mod tests {
    #[test]
    fn both_platforms() {}

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn mac_only() {}

    #[gpui_kit::test]
    #[cfg(target_os = "windows")]
    fn windows_only() {}

    #[cfg(not(target_os = "windows"))]
    fn not_a_test() {}

    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "manual"]
    pub(crate) fn ignored_mac_only() {}

    #[cfg(target_os = "macos")]
    mod inner {
        #[test]
        fn nested() {}
    }

    proptest! {
        #[test]
        #[cfg(unix)]
        fn from_a_macro(x in 0..3u8) {}
    }
}

#[cfg(all(test, target_os = "macos"))]
#[path = "update_tests.rs"]
mod moved;

#[cfg(target_os = "windows")]
mod windows_side;
"##;
    let scan = scan_file(src, &[]);
    let names: Vec<(&str, bool)> = scan
        .tests
        .iter()
        .map(|t| (t.name.as_str(), t.ignored))
        .collect();
    assert_eq!(
        names,
        [
            ("tests::both_platforms", false),
            ("tests::mac_only", false),
            ("tests::windows_only", false),
            ("tests::ignored_mac_only", true),
            ("tests::inner::nested", false),
            ("tests::from_a_macro", false),
        ]
    );
    let verdicts: Vec<(Option<bool>, Option<bool>)> = scan
        .tests
        .iter()
        .map(|t| (runs(&t.cfgs, Os::Mac), runs(&t.cfgs, Os::Windows)))
        .collect();
    assert_eq!(
        verdicts,
        [
            (Some(true), Some(true)),
            (Some(true), Some(false)),
            // Windows-only: the wording pass is a macOS build, so this one is
            // never asked of it. Only `(Some(true), Some(false))` is.
            (Some(false), Some(true)),
            (Some(true), Some(false)),
            (Some(true), Some(false)),
            (Some(true), Some(false)),
        ]
    );
    let mods: Vec<(&str, Option<&str>, bool)> = scan
        .mods
        .iter()
        .map(|m| {
            (
                m.name.as_str(),
                m.path.as_deref(),
                runs(&m.cfgs, Os::Windows) == Some(false),
            )
        })
        .collect();
    assert_eq!(
        mods,
        [
            ("moved", Some("update_tests.rs"), true),
            ("windows_side", None, false),
        ]
    );
    assert!(scan.problems.is_empty(), "{:?}", scan.problems);
    // A predicate the scan doesn't know is said, not guessed.
    assert_eq!(holds("feature = \"x\"", Os::Mac), None);
    assert_eq!(
        runs(&["any(unix, feature = \"x\")".into()], Os::Windows),
        None
    );
    assert_eq!(
        runs(&["all(unix, feature = \"x\")".into()], Os::Windows),
        Some(false)
    );
}

/// A `macro_rules!` writing tests is only readable while the platform stays
/// out of it: the scan can't name what `fn $name` expands to.
#[test]
fn a_macro_that_writes_tests_where_the_platform_matters_is_refused() {
    let quiet = r##"
macro_rules! per_tour {
    ($($tour:ident),*) => {
        mod walk { $( #[gpui_kit::test] fn $tour() {} )* }
    };
}
per_tour!(writing, reading);
"##;
    assert!(scan_file(quiet, &[]).problems.is_empty());
    let gated = r##"
macro_rules! per_tour {
    ($($tour:ident),*) => { $( #[test] fn $tour() {} )* };
}
#[cfg(target_os = "macos")]
per_tour!(writing);
"##;
    let said = scan_file(gated, &[]).problems;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1.contains("per_tour"), "{said:?}");
    let inside = r##"
macro_rules! per_os {
    ($n:ident) => { #[test] #[cfg(not(target_os = "windows"))] fn $n() {} };
}
per_os!(only_here);
"##;
    let said = scan_file(inside, &[]).problems;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1.contains("target_os"), "{said:?}");
}

#[test]
fn the_command_line_is_read_through_its_continuations() {
    let script = "\
    wording) run env BLYGGER_TEST_SPELLING=windows cargo test -p blyg-app --locked -- \\\n\
    \x20 update::tests:: composer::spell_mac:: ;;\n\
    # BLYGGER_TEST_SPELLING=windows in a comment\n";
    let commands = wording_commands(script);
    assert_eq!(commands.len(), 1, "{commands:?}");
    assert_eq!(
        filters(&commands[0]),
        ["update::tests::", "composer::spell_mac::"]
    );
}
