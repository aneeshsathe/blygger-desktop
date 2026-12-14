//! O1, status text: a status colour drawn as text goes through its helper.
//!
//! `over`, `warn`, `amber` and `green` are mark colours: the sync dot, the
//! length bar, a highlight wash. Pale enough for a dot, they don't read as
//! small text (amber was 2:1 on Paper's page). Text takes
//! `Palette::over_text`, `warn_text`, `amber_text` or `green_text`, which
//! the contrast oracle (`contrast_tests.rs`) measures on every page ground,
//! or `on_status_text` on the status bar.
//!
//! A scan of blyg-app's non-test sources: an argument of `.text_color(…)`
//! that reads one of the four raw fields is a violation; one wrapped in
//! `on_status_text(` or `readable(` is not. No baseline: none is left.
//! Limits: it reads `.text_color(…)`'s argument as text, so it doesn't see
//! four ways a raw status colour can still reach text:
//! - a colour bound to a `let` or passed as a function argument first
//!   (`let colour = p.amber;` … `.text_color(colour)`); Discover's, OPML's
//!   and Sent's row states and the extension slots' failure were moved to
//!   the helpers by hand;
//! - a helper's return value (a function that hands back `p.warn`);
//! - a `HighlightStyle`'s `color`, which styles text without
//!   `.text_color`;
//! - any argument containing `readable(`, which is taken on trust whatever
//!   ground it reads against.

use std::path::Path;

/// Files under `src` that may draw a raw status colour as text: the
/// palette's owners.
const EXEMPT: &[&str] = &["theme.rs", "theme_ext.rs"];

const FIELDS: &[&str] = &["over", "warn", "amber", "green"];

/// The argument of each `.text_color(…)` in `text`, whitespace collapsed.
fn text_color_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let open = "text_color(";
    let mut from = 0;
    while let Some(at) = text[from..].find(open) {
        let start = from + at + open.len();
        let mut depth = 1;
        let mut end = start;
        for (i, c) in text[start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                end = start + i;
                break;
            }
        }
        from = end.max(start);
        if end > start {
            out.push(
                text[start..end]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
    }
    out
}

/// Whether `arg` reads a raw status field (`p.over`, `self.palette.warn`),
/// not a helper (`p.over_text()`) or a status-bar colour.
fn raw_status(arg: &str) -> bool {
    if arg.contains("on_status_text(") || arg.contains("readable(") {
        return false;
    }
    FIELDS.iter().any(|f| {
        let dotted = format!(".{f}");
        arg.match_indices(&dotted).any(|(i, _)| {
            let next = arg[i + dotted.len()..].chars().next();
            !next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '(')
        })
    })
}

/// A file's product code: everything before an inline `#[cfg(test)]` test
/// module. A test module in its own file (`mod tests;`, as `about/mod.rs`
/// declares at its top) cuts nothing: cutting there hid the whole file.
fn product(text: &str) -> &str {
    let cut = ["#[cfg(test)]\nmod tests {", "#[cfg(test)]\nmod test {"]
        .iter()
        .filter_map(|m| text.find(m))
        .min();
    &text[..cut.unwrap_or(text.len())]
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("src is readable")
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let rel = path
            .strip_prefix(root)
            .expect("under src")
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            if rel != "hig_visual_tests" {
                walk(&path, root, out);
            }
            continue;
        }
        let test_file = rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs");
        if !rel.ends_with(".rs") || test_file || EXEMPT.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable");
        for arg in text_color_args(product(&text)) {
            if raw_status(&arg) {
                out.push(format!("{rel} | {arg}"));
            }
        }
    }
}

#[test]
fn status_colours_are_drawn_as_text_through_their_helpers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bad = Vec::new();
    walk(&root, &root, &mut bad);
    assert!(
        bad.is_empty(),
        "a raw status colour drawn as text (use `over_text()`, `warn_text()`, \
         `amber_text()`, `green_text()`, or `on_status_text(..)` on the status bar):\n{}",
        bad.join("\n")
    );
}

/// Sites the scan landed on, as they were: Site's "Saved" in raw green,
/// Subscriptions' error-or-muted line, and a status-bar warning (allowed).
#[test]
fn the_scan_catches_raw_status_text() {
    let saved = r#"                        div().text_color(p.green).child("Saved")"#;
    assert_eq!(text_color_args(saved), ["p.green"]);
    assert!(raw_status("p.green"));
    let bad_line = ".text_color(if bad { p.over } else { p.muted })";
    let args = text_color_args(bad_line);
    assert!(raw_status(&args[0]), "{args:?}");
    assert!(raw_status("self.palette.warn"));
    assert!(!raw_status("p.green_text()"));
    assert!(!raw_status("self.palette.on_status_text(p.warn)"));
    assert!(!raw_status("p.overlay"));
    assert!(!raw_status("p.muted"));
}

/// `about/mod.rs` declares `#[cfg(test)] mod tests;` above its code: a cut
/// at any `mod tests` hid its raw warning, which the scan missed.
#[test]
fn a_test_module_in_its_own_file_hides_nothing() {
    let about = "#[cfg(test)]\nmod tests;\n\nfn f() { div().text_color(p.warn) }\n";
    assert_eq!(text_color_args(product(about)), ["p.warn"]);
    let inline = "fn f() {}\n#[cfg(test)]\nmod tests {\n    x.text_color(p.warn)\n}\n";
    assert!(text_color_args(product(inline)).is_empty());
}
