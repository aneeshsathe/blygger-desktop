//! The TK grammar has one scanner, and one wording for its errors.
//!
//! `blyg_ai::prompts::parse_scopes` was a second, independent port of the
//! studio's `tk.ts::parseScopes`. It drifted three ways: it did not skip
//! tokens written inside code (studio 0.41.1, #68), so one scope index
//! meant different scopes to the two parsers; it took a scope's source ids
//! from the output as well as the instruction (studio 0.32.2, #60); and it
//! kept the pre-0.72 nested-scope reason, without the instruction
//! studio#184 added — a string a user reads, through `prompts::tk_input`'s
//! `working copy has malformed TK scopes: {reason}`. Which wording appeared
//! depended on which parser noticed.
//!
//! So this scan reads the product sources of the workspace's crates and
//! finds every function that walks the grammar: one that looks for both
//! `[TK]` and `[/TK]` in text. Each must do one of:
//!
//! - live in `blyg-render/src/tk.rs`, the grammar's one home (what the
//!   studio re-syncs track);
//! - have a line in `tests/fixtures/tk-grammar-allow.txt` saying why it
//!   reads the tokens itself.
//!
//! It also finds every copy of the nested-scope reason, in the workspace's
//! Rust sources and in the dev docs it is written in ([`DOCS`]), and wants
//! each to be the whole of [`NESTED_SCOPE_REASON`] in a file that names the
//! constant — so a copy can't be left behind when the studio rewords it
//! again.
//!
//! It reads names, not types: it can't tell that a file naming the constant
//! quotes it in the right place, and a scanner that reached the tokens
//! through constants of its own would pass. It refuses the shape that went
//! wrong, a second walk over the grammar with answers of its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use blyg_render::NESTED_SCOPE_REASON;

/// The grammar's one home: any function here may walk the tokens.
const HOME: &str = "blyg-render/src/tk.rs";

const ALLOW_FILE: &str = "crates/blyg-render/tests/fixtures/tk-grammar-allow.txt";

/// This file, which holds a stale copy of the wording and a second parser
/// on purpose, as the evidence that the scans below bite.
const SELF: &str = "crates/blyg-render/tests/it/one_tk_parser.rs";

/// The opening and closing tokens. A function that looks for both is
/// pairing them into scopes; one that looks for the opening alone is a
/// guard (`md.contains("[TK]")`), and one that only replaces them defangs.
const OPEN: &str = "[TK]";
const CLOSE: &str = "[/TK]";

/// The string methods that look for a token.
const SEARCHES: &[&str] = &[
    "find",
    "rfind",
    "match_indices",
    "rmatch_indices",
    "contains",
    "split",
    "rsplit",
    "splitn",
    "rsplitn",
    "split_once",
    "rsplit_once",
    "split_terminator",
    "starts_with",
    "ends_with",
    "strip_prefix",
    "strip_suffix",
];

/// Enough of the nested-scope reason to find a stale copy of it: the
/// pre-0.72 wording and the current one both hold this much.
/// `the_marker_is_part_of_the_reason` fails if a re-sync words it without.
const MARKER: &str = "nested TK scope";

/// A function: `(file under crates/, name)`.
type Key = (String, String);

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A `fn` line: where its name is in `line`.
fn header(line: &str) -> Option<std::ops::Range<usize>> {
    let mut rest = line.trim_start();
    if let Some(r) = rest.strip_prefix("pub") {
        let r = match r.strip_prefix('(') {
            Some(inner) => &inner[inner.find(')')? + 1..],
            None => r,
        };
        if !r.starts_with(' ') {
            return None;
        }
        rest = r.trim_start();
    }
    for word in ["const ", "async ", "unsafe ", "extern "] {
        if let Some(r) = rest.strip_prefix(word) {
            rest = r.trim_start();
        }
    }
    let name = rest.strip_prefix("fn ")?.trim_start();
    let len = name.chars().take_while(|c| is_ident(*c)).count();
    if len == 0 {
        return None;
    }
    let start = line.len() - name.len();
    Some(start..start + len)
}

/// The functions of one file, by name (a method and a free function of one
/// name are read as one), each from its `fn` line to the next one with
/// comments cut. Stops at an inline `#[cfg(test)] mod … {`.
fn functions(text: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<String> = None;
    let lines: Vec<&str> = text.lines().collect();
    for (n, raw) in lines.iter().enumerate() {
        let inline_tests = raw.starts_with("#[cfg(test)]")
            && lines
                .get(n + 1)
                .is_some_and(|l| l.starts_with("mod ") && l.trim_end().ends_with('{'));
        if inline_tests {
            break;
        }
        let line = match raw.find("//") {
            Some(i) => &raw[..i],
            None => raw,
        };
        if let Some(name) = header(line) {
            current = Some(line[name].to_string());
        }
        if let Some(key) = current.clone() {
            let body = out.entry(key).or_default();
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

/// Whether `body` looks for `token` with one of [`SEARCHES`].
fn searches_for(body: &str, token: &str) -> bool {
    let needle = format!("(\"{token}\"");
    body.match_indices(&needle)
        .any(|(i, _)| SEARCHES.iter().any(|m| body[..i].ends_with(m)))
}

/// Whether `body` walks the grammar: it looks for an opening token and a
/// closing one, so it is pairing them into scopes.
fn walks_scopes(body: &str) -> bool {
    searches_for(body, OPEN) && searches_for(body, CLOSE)
}

/// Every second walk over the grammar in `files` (path under `crates/` →
/// source), given the reviewed exceptions `allow`. One message per finding.
fn scan_scanners(files: &BTreeMap<String, String>, allow: &BTreeMap<Key, String>) -> Vec<String> {
    let mut walkers: Vec<Key> = Vec::new();
    for (path, text) in files {
        for (name, body) in functions(text) {
            if walks_scopes(&body) {
                walkers.push((path.clone(), name));
            }
        }
    }
    let mut bad = Vec::new();
    for key in &walkers {
        let (path, name) = key;
        if path == HOME || allow.contains_key(key) {
            continue;
        }
        bad.push(format!(
            "crates/{path} `{name}` looks for both `{OPEN}` and `{CLOSE}` itself, so it is a \
             second walk over the TK grammar. The last one drifted: blyg-ai's own `parse_scopes` \
             did not skip tokens written in code, read a scope's sources from its output as well \
             as its instruction, and kept a nested-scope reason a user reads. Call \
             `blyg_render::parse_scopes` (it gives the scopes and the studio's own error \
             reasons); or, if this function must read the tokens itself, add the line \
             `{path} {name} | <why it reads them here>` to {ALLOW_FILE}."
        ));
    }
    for (path, name) in allow.keys() {
        if !walkers.contains(&(path.clone(), name.clone())) {
            bad.push(format!(
                "{ALLOW_FILE} lists `{path} {name}`, but no function of that name in that file \
                 looks for both TK tokens now (it was renamed, moved, or now calls \
                 `blyg_render::parse_scopes`). Delete the line, or correct its path and name."
            ));
        }
    }
    bad.sort();
    bad
}

/// `s` with every run of whitespace as one space: a wrapped doc line and a
/// code literal then read alike.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every copy of the nested-scope reason in `files` (path → text) that is
/// stale, or sits loose from the constant.
fn scan_wording(files: &BTreeMap<String, String>) -> Vec<String> {
    let whole = one_line(NESTED_SCOPE_REASON);
    let mut bad = Vec::new();
    for (path, text) in files {
        if path == SELF {
            continue;
        }
        let names_const = text.contains("NESTED_SCOPE_REASON");
        for (at, _) in text.match_indices(MARKER) {
            // Enough of what follows to hold the whole reason however it is
            // wrapped, indented or quoted.
            let end = next_boundary(text, (at + whole.len() * 2).min(text.len()));
            let tail = one_line(&text[at..end]);
            let line = text[..at].lines().count().max(1);
            if !tail.starts_with(&whole) {
                let said: String = tail.chars().take(whole.chars().count()).collect();
                bad.push(format!(
                    "{path}:{line} says `{said}` where the TK grammar's one wording is \
                     `{NESTED_SCOPE_REASON}` (`blyg_render::NESTED_SCOPE_REASON`, the studio's \
                     `tk.ts` at 0.72, studio#184). A second copy of it went stale once already, \
                     in blyg-ai, where a user read it. Quote the constant, or all of its text."
                ));
            } else if !names_const {
                bad.push(format!(
                    "{path}:{line} quotes the nested-scope reason but the file never names \
                     `NESTED_SCOPE_REASON`, so a re-sync that rewords it would leave this copy \
                     behind. Read the constant (in code), or name it beside the quote (in a doc)."
                ));
            }
        }
    }
    bad.sort();
    bad
}

/// `i`, or the next char boundary after it.
fn next_boundary(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i += 1;
    }
    i
}

/// The repository root (no `..` components, so a path under it strips).
fn repo_dir() -> PathBuf {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    crate_dir.parent().unwrap().parent().unwrap().to_path_buf()
}

fn crates_dir() -> PathBuf {
    repo_dir().join("crates")
}

/// A file of tests: `*_tests.rs`, `tests.rs`, or under a `tests/` directory.
fn is_test_file(rel: &str) -> bool {
    rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") || rel.contains("/tests/")
}

/// Every file under `dir` with extension `ext`, by its path under `base`.
fn files_under(dir: &Path, ext: &str, base: &Path, out: &mut BTreeMap<String, String>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            files_under(&p, ext, base, out);
        } else if p.extension().is_some_and(|e| e == ext) {
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().to_string();
            out.insert(rel.replace('\\', "/"), std::fs::read_to_string(&p).unwrap());
        }
    }
}

/// Every workspace member's crate directory (a leftover directory under
/// `crates/` isn't a member, so it isn't built).
fn member_dirs() -> Vec<PathBuf> {
    let manifest: toml::Table = toml::from_str(include_str!("../../../../Cargo.toml")).unwrap();
    manifest["workspace"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| crates_dir().join(m.as_str().unwrap().trim_start_matches("crates/")))
        .collect()
}

/// The product sources of every workspace crate, by path under `crates/`.
fn product_files() -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for dir in member_dirs() {
        let src = dir.join("src");
        if src.is_dir() {
            files_under(&src, "rs", &crates_dir(), &mut all);
        }
    }
    all.retain(|rel, _| !is_test_file(rel));
    all
}

/// The dev docs that describe the grammar, each read for a copy of the
/// reason. Named one by one rather than walked: `docs/` holds a directory
/// a pull request may skip the Rust jobs for (`scripts/ci-skip.py`'s
/// `SKIP`), and a test that walked `docs` would read it. A doc not listed
/// here is not scanned — the limit of this half of the check — and
/// `the_scanned_docs_exist` fails on a listed one that moved.
const DOCS: &[&str] = &[
    "docs/AI.md",
    "docs/BLYGGER-SPEC-DIGEST.md",
    "docs/CONFORMANCE-READER.md",
    "docs/RENDER.md",
];

/// Every Rust source of every workspace crate (its tests included) and
/// every doc in [`DOCS`], by the path a message should name.
fn sources_and_docs() -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for dir in member_dirs() {
        for sub in ["src", "tests", "examples"] {
            let d = dir.join(sub);
            if d.is_dir() {
                files_under(&d, "rs", &repo_dir(), &mut all);
            }
        }
    }
    for doc in DOCS {
        let p = repo_dir().join(doc);
        if let Ok(text) = std::fs::read_to_string(&p) {
            all.insert((*doc).to_string(), text);
        }
    }
    all
}

/// `<path under crates/> <function> | <reason>` lines.
fn parse_allow(text: &str) -> BTreeMap<Key, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (entry, reason) = line
            .split_once(" | ")
            .unwrap_or_else(|| panic!("tk-grammar-allow.txt line {}: no ` | <reason>`", n + 1));
        assert!(!reason.trim().is_empty(), "line {}: empty reason", n + 1);
        let (path, name) = entry
            .split_once(' ')
            .unwrap_or_else(|| panic!("line {}: `<path> <function> | <reason>`", n + 1));
        out.insert(
            (path.to_string(), name.trim().to_string()),
            reason.trim().to_string(),
        );
    }
    out
}

const ALLOW: &str = include_str!("../fixtures/tk-grammar-allow.txt");

#[test]
fn the_tk_grammar_has_one_scanner() {
    let bad = scan_scanners(&product_files(), &parse_allow(ALLOW));
    assert!(
        bad.is_empty(),
        "tests/it/one_tk_parser.rs found {} second scanner(s) of the TK grammar:\n\n{}\n",
        bad.len(),
        bad.join("\n\n")
    );
}

#[test]
fn the_nested_scope_reason_is_written_once() {
    let bad = scan_wording(&sources_and_docs());
    assert!(
        bad.is_empty(),
        "tests/it/one_tk_parser.rs found {} copy/copies of the nested-scope reason that are \
         stale or loose from the constant:\n\n{}\n",
        bad.len(),
        bad.join("\n\n")
    );
}

#[test]
fn the_scanned_docs_exist() {
    for doc in DOCS {
        assert!(
            repo_dir().join(doc).is_file(),
            "{doc} is in DOCS (tests/it/one_tk_parser.rs) but isn't there: it was renamed or \
             removed, so the scan above stopped reading it"
        );
    }
}

#[test]
fn the_marker_is_part_of_the_reason() {
    assert!(
        NESTED_SCOPE_REASON.contains(MARKER),
        "a re-sync reworded NESTED_SCOPE_REASON to {NESTED_SCOPE_REASON:?}, which no longer holds \
         {MARKER:?}, so the scan above would find no stale copy of the old wording. Set MARKER to \
         a piece of the new reason that an old copy would hold too."
    );
}

// ---- the scans' own evidence ----

fn sources(files: &[(&str, &str)]) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|(p, t)| ((*p).to_string(), (*t).to_string()))
        .collect()
}

/// `blyg_ai::prompts::parse_scopes` as it was at 104c76e, cut to its scan:
/// the second walk this check refuses, with the stale reason it gave.
const OLD_AI_PARSER: &str = r#"
/// `tk.ts::parseScopes`: linear scan, no nesting, no bracket balancing.
pub fn parse_scopes(content_md: &str) -> (Vec<TkScope>, Vec<TkParseError>) {
    let mut scopes = vec![];
    let mut errors = vec![];
    let mut i = 0;
    while let Some(rel) = content_md[i..].find("[TK]") {
        let tk = i + rel;
        let Some(close_rel) = content_md[tk + 4..].find("[/TK]") else {
            errors.push(TkParseError {
                at: tk,
                reason: "unterminated scope (missing [/TK])".into(),
            });
            break;
        };
        let close = tk + 4 + close_rel;
        if let Some(n) = content_md[tk + 4..].find("[TK]").map(|r| tk + 4 + r)
            && n < close
        {
            errors.push(TkParseError {
                at: n,
                reason: "nested TK scopes are not supported".into(),
            });
            i = close + 5;
            continue;
        }
        let eq = content_md[tk + 4..]
            .find("[=]")
            .map(|r| tk + 4 + r)
            .filter(|&e| e < close);
        i = close + 5;
    }
    (scopes, errors)
}
"#;

#[test]
fn the_scan_refuses_the_ai_crates_second_parser() {
    let bad = scan_scanners(
        &sources(&[("blyg-ai/src/prompts.rs", OLD_AI_PARSER)]),
        &BTreeMap::new(),
    );
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(
        bad[0].contains("crates/blyg-ai/src/prompts.rs `parse_scopes`"),
        "{}",
        bad[0]
    );
    assert!(bad[0].contains("blyg_render::parse_scopes"), "{}", bad[0]);
}

#[test]
fn the_scan_refuses_the_reason_the_ai_crate_gave() {
    let bad = scan_wording(&sources(&[(
        "crates/blyg-ai/src/prompts.rs",
        OLD_AI_PARSER,
    )]));
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(
        bad[0].starts_with("crates/blyg-ai/src/prompts.rs:22 says"),
        "{}",
        bad[0]
    );
    assert!(bad[0].contains(NESTED_SCOPE_REASON), "{}", bad[0]);
}

#[test]
fn the_home_and_a_listed_scanner_pass() {
    let text = "fn parse_scopes(md: &str) {\n    let a = md.find(\"[TK]\");\n    \
                let b = md.find(\"[/TK]\");\n}\n";
    assert_eq!(
        scan_scanners(&sources(&[(HOME, text)]), &BTreeMap::new()),
        Vec::<String>::new()
    );
    let elsewhere = sources(&[("blyg-core/src/model.rs", text)]);
    let allow = parse_allow("blyg-core/src/model.rs parse_scopes | the published-length strip");
    assert_eq!(scan_scanners(&elsewhere, &allow), Vec::<String>::new());
    assert_eq!(scan_scanners(&elsewhere, &BTreeMap::new()).len(), 1);
}

#[test]
fn a_guard_a_defang_and_a_token_list_are_not_scanners() {
    let text = r#"
fn needs_a_parse(md: &str) -> bool {
    md.contains("[TK]")
}

fn defang(s: &str) -> String {
    s.replace("[/TK]", "").replace("[TK]", "").replace("[=]", "")
}

fn caret_back(new: &str) -> usize {
    new.len() - "[/TK]".len()
}

fn token_at(rest: &str) -> Option<&&str> {
    ["[TK]", "[/TK]", "[=]"].iter().find(|m| rest.starts_with(**m))
}
"#;
    assert_eq!(
        scan_scanners(
            &sources(&[("blyg-app/src/composer/spell.rs", text)]),
            &BTreeMap::new()
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_listed_function_that_no_longer_scans_is_reported() {
    let allow = parse_allow(
        "blyg-core/src/tk.rs parse | the provenance keying parser\n\
         blyg-core/src/tk.rs gone_since | it was removed",
    );
    let text = "fn parse(md: &str) {\n    md.find(\"[TK]\");\n    md.find(\"[/TK]\");\n}\n";
    let bad = scan_scanners(&sources(&[("blyg-core/src/tk.rs", text)]), &allow);
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(
        bad[0].contains("`blyg-core/src/tk.rs gone_since`"),
        "{}",
        bad[0]
    );
}

#[test]
fn a_doc_may_quote_the_reason_whole_beside_the_constant() {
    // Wrapped as a doc wraps it, with the constant named: fine.
    let wrap = NESTED_SCOPE_REASON.find("mark").unwrap();
    let good = format!(
        "`NESTED_SCOPE_REASON` is now the studio's\n  \"{}\n  {}\".\n",
        NESTED_SCOPE_REASON[..wrap].trim_end(),
        &NESTED_SCOPE_REASON[wrap..]
    );
    assert_eq!(
        scan_wording(&sources(&[("docs/RENDER.md", &good)])),
        Vec::<String>::new()
    );
    // The same quote with no mention of the constant: a copy left to go stale.
    let loose = format!("Its reason is `{NESTED_SCOPE_REASON}`.\n");
    let bad = scan_wording(&sources(&[("docs/RENDER.md", &loose)]));
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(bad[0].contains("never names"), "{}", bad[0]);
}
