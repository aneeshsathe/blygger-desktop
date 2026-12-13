//! HIG plan 04, oracle O5 (AI disclosure): every AI helper that writes
//! post text records provenance, so the text is disclosed as generated
//! when it's published (HIG `generative-ai` › Transparency; the HIG plan's
//! Decisions, 2026-12-13: "Disclose proofread like every other AI
//! helper").
//!
//! Provenance is what discloses: `Backend::save_with_provenance` stores
//! one entry per TK scope, and the blyg shows it on the published post
//! (docs/AI.md › Provenance). A helper whose output reaches the post by a
//! plain write leaves no trace of the AI. Proofread does that today: its
//! fixes are applied with `splice_editor` / `Backend::save` and no
//! provenance (`ai_accept_proofread`), a choice the Decisions reversed.
//!
//! The scan reads blyg-app's product sources that run AI: every file under
//! `src/ai/`, and any other file that names `blyg_ai` and runs a provider
//! (`.generate(`). In them, each function (closures belong to theirs) that
//! **writes post text**, by calling
//!
//!   `splice_editor(`, `.save(`, `.save_typing(`, `.create_draft(`,
//!   `.create_stub(`, `.create_scratch(` or `agentic_write::send(`,
//!
//! must also **record provenance** in the same function: call
//! `save_with_provenance(` or `ai_write(` (which does), build it with
//! `provenance_with(`, set `ai.pending` (the editor's save path picks it
//! up), or name the agent (`AgentInput`, the agentic edition's own
//! disclosure). A function that doesn't is a line of
//! `tests/fixtures/hig-ai-disclosure-baseline.txt`:
//!
//! - `undisclosed <path> <fn> <write set> | <reason>`: AI output written with no
//!   provenance. This is the HIG debt the Decisions settled; it only
//!   shrinks, and proofread is the first entry.
//! - `not-ai-text <path> <fn> <write set> | <reason>`: the function writes, but not AI
//!   output (an empty `[TK][/TK]`, a reply stub, a demo scene's sample
//!   text, a quote the user picked). A reviewed exemption.
//!
//! The write set (`splice_editor=1,save=1`: each write call and how many
//! times) is what the review covered: a listed function that gains or
//! loses a write fails until the line is reviewed again, so a dispatcher
//! like `ai_run` isn't exempt for writes it adds later. A function that
//! writes without provenance and isn't listed fails; so does a line whose
//! function no longer does.
//!
//! Limits: it reads names, not data flow. A function that records
//! provenance anywhere passes for all its writes (`ai_done` writes the
//! blyg's own generated text with `splice_editor` beside its
//! `ai_write`s); a helper writing from a file outside the scope above is
//! not seen; and it doesn't check that a provenance entry names the right
//! model. It refuses the shape that went wrong: a new helper's output
//! saved like a keystroke.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const BASELINE: &str = include_str!("../fixtures/hig-ai-disclosure-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-core/tests/fixtures/hig-ai-disclosure-baseline.txt";

/// Calls that put text into a post (or a new one), and the name a
/// baseline line's write set gives each.
const WRITES: &[(&str, &str)] = &[
    ("splice_editor(", "splice_editor"),
    (".save(", "save"),
    (".save_typing(", "save_typing"),
    (".create_draft(", "create_draft"),
    (".create_stub(", "create_stub"),
    (".create_scratch(", "create_scratch"),
    ("agentic_write::send(", "agentic_send"),
];

/// What records provenance (or, for the agentic edition, names the agent).
const RECORDS: &[&str] = &[
    "save_with_provenance(",
    "ai_write(",
    "provenance_with(",
    "ai.pending = Some",
    "AgentInput",
];

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The name in a `fn` line, if it is one.
fn fn_name(line: &str) -> Option<String> {
    let mut rest = line.trim_start();
    if let Some(r) = rest.strip_prefix("pub") {
        rest = match r.strip_prefix('(') {
            Some(inner) => &inner[inner.find(')')? + 1..],
            None => r,
        };
        if !rest.starts_with(' ') {
            return None;
        }
        rest = rest.trim_start();
    }
    for word in ["const ", "async ", "unsafe "] {
        if let Some(r) = rest.strip_prefix(word) {
            rest = r.trim_start();
        }
    }
    let name: String = rest
        .strip_prefix("fn ")?
        .trim_start()
        .chars()
        .take_while(|c| is_ident(*c))
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The functions of one file by name, each body from its `fn` line to the
/// next one, comments cut. Stops at an inline `#[cfg(test)] mod … {`.
fn functions(text: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<String> = None;
    let lines: Vec<&str> = text.lines().collect();
    for (n, raw) in lines.iter().enumerate() {
        if raw.starts_with("#[cfg(test)]")
            && lines
                .get(n + 1)
                .is_some_and(|l| l.starts_with("mod ") && l.trim_end().ends_with('{'))
        {
            break;
        }
        let line = match raw.find("//") {
            Some(i) => &raw[..i],
            None => raw,
        };
        if let Some(name) = fn_name(line) {
            out.entry(name.clone()).or_default();
            current = Some(name);
        }
        if let Some(body) = current.as_ref().and_then(|k| out.get_mut(k)) {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

/// Whether `path` (under `crates/`) with `text` runs AI.
fn in_scope(path: &str, text: &str) -> bool {
    path.starts_with("blyg-app/src/ai/")
        || (text.contains("blyg_ai") && text.contains(".generate("))
}

/// A function's write set: each write call it makes and how many times,
/// as `splice_editor=1,save=1`.
fn write_set(body: &str) -> String {
    WRITES
        .iter()
        .filter_map(|(call, name)| {
            let n = body.matches(call).count();
            (n > 0).then(|| format!("{name}={n}"))
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// `(path, fn)` → its write set, for each function in scope that writes
/// post text and records no provenance.
fn undisclosed(files: &BTreeMap<String, String>) -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    for (path, text) in files {
        if !in_scope(path, text) {
            continue;
        }
        for (name, body) in functions(text) {
            let set = write_set(&body);
            if !set.is_empty() && !RECORDS.iter().any(|r| body.contains(r)) {
                out.insert((path.clone(), name), set);
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// AI output written with no provenance: HIG debt.
    Undisclosed,
    /// A write that isn't AI output: reviewed.
    NotAiText,
}

/// A baseline line: its kind and the write set that was reviewed.
type Listed = BTreeMap<(String, String), (Kind, String)>;

/// `<kind> <path> <fn> <write set> | <reason>` lines.
fn parse_baseline(text: &str) -> Listed {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = n + 1;
        let (entry, reason) = line
            .split_once(" | ")
            .unwrap_or_else(|| panic!("{BASELINE_PATH} line {at}: no ` | <reason>`"));
        assert!(
            !reason.trim().is_empty(),
            "{BASELINE_PATH} line {at}: empty reason"
        );
        let words: Vec<&str> = entry.split_whitespace().collect();
        let [kind, path, name, set] = words[..] else {
            panic!("{BASELINE_PATH} line {at}: `<kind> <path> <fn> <write set> | <reason>`");
        };
        let kind = match kind {
            "undisclosed" => Kind::Undisclosed,
            "not-ai-text" => Kind::NotAiText,
            k => panic!("{BASELINE_PATH} line {at}: kind `{k}` is not undisclosed or not-ai-text"),
        };
        out.insert(
            (path.to_string(), name.to_string()),
            (kind, set.to_string()),
        );
    }
    out
}

fn scan(files: &BTreeMap<String, String>, baseline: &Listed) -> Vec<String> {
    let found = undisclosed(files);
    let mut bad = Vec::new();
    for ((path, name), set) in &found {
        match baseline.get(&(path.clone(), name.clone())) {
            Some((_, listed)) if listed == set => {}
            Some((_, listed)) => bad.push(format!(
                "crates/{path} `{name}` writes post text with no provenance, and its writes \
                 changed: {BASELINE_PATH} reviewed `{listed}`, it now makes `{set}`. A listed \
                 function's review covers only the writes it had: if the new one writes AI \
                 output, write it through `ai_write`; if not, review it and update the line's \
                 write set."
            )),
            None => bad.push(format!(
                "crates/{path} `{name}` writes post text ({set}) and records no provenance. If \
                 it writes AI output, write it through `ai_write` (or \
                 `Backend::save_with_provenance`, with `generate::provenance_with`), so the \
                 text is disclosed as generated when published (HIG generative-ai › \
                 Transparency). If what it writes isn't AI output, add \
                 `not-ai-text {path} {name} {set} | <what it writes>` to {BASELINE_PATH}."
            )),
        }
    }
    let seen: BTreeSet<&(String, String)> = found.keys().collect();
    for ((path, name), (kind, _)) in baseline {
        if !seen.contains(&(path.clone(), name.clone())) {
            let what = match kind {
                Kind::Undisclosed => "now records provenance (or no longer writes): it was fixed",
                Kind::NotAiText => "no longer writes without provenance (or was renamed or moved)",
            };
            bad.push(format!(
                "{BASELINE_PATH} lists `{path} {name}`, which {what}. Delete the line (the \
                 baseline only shrinks)."
            ));
        }
    }
    bad
}

fn crates_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn is_test_file(rel: &str) -> bool {
    rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") || rel.contains("/tests/")
}

fn product_files(dir: &Path, out: &mut BTreeMap<String, String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            product_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let rel = p.strip_prefix(crates_dir()).unwrap();
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !is_test_file(&rel) {
                out.insert(rel, std::fs::read_to_string(&p).unwrap());
            }
        }
    }
}

#[test]
fn every_ai_helper_that_writes_text_records_provenance() {
    let mut files = BTreeMap::new();
    product_files(&crates_dir().join("blyg-app/src"), &mut files);
    let bad = scan(&files, &parse_baseline(BASELINE));
    assert!(
        bad.is_empty(),
        "tests/it/hig_ai_disclosure.rs (HIG 04 O5) found {} problem(s):\n\n{}\n",
        bad.len(),
        bad.join("\n\n")
    );
}

/// `ai_accept_proofread` as it is at 0.34.0
/// (`crates/blyg-app/src/ai/view.rs`), verbatim but for the toast.
const PROOFREAD_0_34: &str = r#"
impl MainView {
    fn ai_accept_proofread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Proofread {
            item,
            text,
            suggestions,
            ..
        }) = self.ai.overlay.take()
        else {
            return;
        };
        self.focus_after_sheet(window, cx);
        let Some(old) = self.ai_text_of(&item, cx).filter(|t| *t == text) else {
            self.show_toast("The post changed since; proofread it again", None, cx);
            return;
        };
        // Not generated prose: a plain edit, no provenance.
        let new = prompts::apply_suggestions(&old, &suggestions);
        if self.current.as_ref().is_some_and(|c| c.local_id == item) {
            self.splice_editor(&old, &new, None, window, cx);
        } else if let Err(e) = self.backend.save(&item, &new) {
            self.show_toast(format!("Couldn't save: {e}"), None, cx);
            return;
        }
    }
"#;

/// `ai_accept_shorten` as it is at 0.34.0: the shape that discloses.
const SHORTEN_0_34: &str = r#"
    fn ai_accept_shorten(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Shorten {
            item,
            before,
            after,
            model,
            ..
        }) = self.ai.overlay.take()
        else {
            return;
        };
        self.focus_after_sheet(window, cx);
        let Some(old) = self.ai_text_of(&item, cx).filter(|t| *t == before) else {
            self.show_toast("The post changed since; shorten it again", None, cx);
            return;
        };
        let Some(scopes) = generate::provenance_with(None, &after, 0, prov(&model, vec![])) else {
            return;
        };
        self.ai_write(&item, &old, after, scopes, None, window, cx);
    }
}
"#;

fn view(text: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("blyg-app/src/ai/view.rs".to_string(), text.to_string())])
}

/// The real instance: proofread's fixes are written with no provenance.
#[test]
fn proofread_applied_without_provenance_is_caught() {
    let files = view(&format!("{PROOFREAD_0_34}{SHORTEN_0_34}"));
    let bad = scan(&files, &BTreeMap::new());
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(
        bad[0].contains("crates/blyg-app/src/ai/view.rs `ai_accept_proofread`"),
        "{}",
        bad[0]
    );
    assert!(
        bad[0].contains("(splice_editor=1,save=1)"),
        "names both writes: {}",
        bad[0]
    );
    // Listed as the HIG debt, it passes; written through `ai_write` like
    // shorten, the line goes stale and must be deleted.
    let listed = parse_baseline(
        "undisclosed blyg-app/src/ai/view.rs ai_accept_proofread splice_editor=1,save=1 | fixes applied as a plain edit",
    );
    assert_eq!(scan(&files, &listed), Vec::<String>::new());
    let fixed = PROOFREAD_0_34.replace(
        "self.splice_editor(&old, &new, None, window, cx);",
        "self.ai_write(&item, &old, new, scopes, None, window, cx);",
    );
    let fixed = fixed.replace("self.backend.save(&item, &new)", "Ok::<(), ()>(())");
    let bad = scan(&view(&format!("{fixed}{SHORTEN_0_34}")), &listed);
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(bad[0].contains("it was fixed"), "{}", bad[0]);
}

/// A new helper whose output goes in like a keystroke fails, in `ai/` or
/// in any file that runs a provider.
#[test]
fn a_new_undisclosed_helper_is_caught() {
    let shorten_plain = SHORTEN_0_34
        .replace(
            "let Some(scopes) = generate::provenance_with(None, &after, 0, prov(&model, vec![])) else {\n            return;\n        };\n",
            "",
        )
        .replace(
            "self.ai_write(&item, &old, after, scopes, None, window, cx);",
            "self.splice_editor(&old, &after, None, window, cx);",
        );
    let bad = scan(
        &view(&format!("impl X {{{shorten_plain}")),
        &BTreeMap::new(),
    );
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(bad[0].contains("`ai_accept_shorten`"), "{}", bad[0]);

    let elsewhere = r#"
use blyg_ai::Provider;
fn summarize_into_draft(backend: &dyn Backend, p: &dyn Provider) {
    let out = p.generate(req, &mut |_| {}).unwrap();
    backend.create_draft(Kind::Thread, &out.text).unwrap();
}
"#;
    let files = BTreeMap::from([(
        "blyg-app/src/reading/summary.rs".to_string(),
        elsewhere.to_string(),
    )]);
    let bad = scan(&files, &BTreeMap::new());
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(bad[0].contains("`summarize_into_draft`"), "{}", bad[0]);

    // The same function in a file that runs no AI is not this oracle's.
    let plain = BTreeMap::from([(
        "blyg-app/src/reading/summary.rs".to_string(),
        elsewhere.replace("blyg_ai", "blyg_core"),
    )]);
    assert_eq!(scan(&plain, &BTreeMap::new()), Vec::<String>::new());
}

#[test]
fn comments_and_inline_tests_are_not_writes() {
    let text = r#"
fn explain() {
    // self.splice_editor(&old, &new, None, window, cx) would be wrong here.
}

#[cfg(test)]
mod tests {
    fn helper() { backend.save(&id, "x").unwrap(); }
}
"#;
    assert_eq!(scan(&view(text), &BTreeMap::new()), Vec::<String>::new());
}

/// A listed dispatcher that gains a write is reviewed again: its
/// exemption covered only the writes it had.
#[test]
fn a_new_write_in_a_listed_function_is_caught() {
    let ai_run = r#"
    fn ai_run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if action == Action::NewGap {
            self.splice_editor(&text, &new, Some(at + 4), window, cx);
            return;
        }
    }
"#;
    let listed = parse_baseline(
        "not-ai-text blyg-app/src/ai/view.rs ai_run splice_editor=1 | inserts an empty [TK][/TK]",
    );
    assert_eq!(scan(&view(ai_run), &listed), Vec::<String>::new());
    let grown = ai_run.replace(
        "            return;\n        }\n",
        "            return;\n        }\n        self.splice_editor(&text, &generated, None, window, cx);\n",
    );
    let bad = scan(&view(&grown), &listed);
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(
        bad[0].contains("reviewed `splice_editor=1`, it now makes `splice_editor=2`"),
        "{}",
        bad[0]
    );
}
