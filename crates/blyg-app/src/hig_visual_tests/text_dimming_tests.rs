//! O1, the other half: text isn't dimmed where it is drawn.
//!
//! The contrast oracle (`contrast_tests.rs`) measures palette tokens. A view that
//! writes `.text_color(p.muted.opacity(0.8))`, or `.text_color(p.muted)
//! .opacity(0.6)`, draws a colour no theme declares and the oracle never
//! sees (`focus.rs`, `serendipity.rs`, the toolbar's key hints). Dimmed
//! text belongs in the palette, as a token the contrast oracle measures;
//! `theme.rs`, which owns the palette, is exempt.
//!
//! A scan of blyg-app's non-test sources for either shape. Today's sites
//! are a shrink-only list (`fixtures/hig-text-dimming-baseline.txt`, by
//! file and colour, with a count). Limits: it reads text, so a dimmed
//! colour bound to a variable first (`let color = muted.opacity(0.45)`)
//! and passed later isn't seen, nor is dimming in a helper's return value.

use std::collections::BTreeMap;
use std::path::Path;

const BASELINE: &str = include_str!("../../fixtures/hig-text-dimming-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-text-dimming-baseline.txt";

/// Files under `src` that may dim text: the palette's owner.
const EXEMPT: &[&str] = &["theme.rs"];

/// Each dimmed `text_color` in `text`, as the colour expression (with
/// ` then .opacity(..)` when the element is dimmed after it).
fn dimmed(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let open = "text_color(";
    let mut from = 0;
    while let Some(at) = text[from..].find(open) {
        let start = from + at + open.len();
        // The argument, to its matching paren.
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
        if end <= start {
            continue;
        }
        let arg: String = text[start..end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let after = text[end + 1..].trim_start();
        if arg.contains(".opacity(") {
            out.push(arg);
        } else if after.starts_with(".opacity(") {
            out.push(format!("{arg} then .opacity(..)"));
        }
    }
    out
}

/// A file's product code: everything before an inline `#[cfg(test)]` test
/// module. A test module in its own file (`mod tests;`, as `about/mod.rs`
/// declares at its top) cuts nothing: cutting there hid the whole file.
pub(super) fn product(text: &str) -> &str {
    let cut = ["#[cfg(test)]\nmod tests {", "#[cfg(test)]\nmod test {"]
        .iter()
        .filter_map(|m| text.find(m))
        .min();
    &text[..cut.unwrap_or(text.len())]
}

fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, usize>) {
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
        for arg in dimmed(product(&text)) {
            *out.entry(format!("{rel} | {arg}")).or_default() += 1;
        }
    }
}

fn violations() -> BTreeMap<String, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut counts = BTreeMap::new();
    walk(&root, &root, &mut counts);
    counts
        .into_iter()
        .map(|(k, n)| (k, format!("{n} site{}", if n == 1 { "" } else { "s" })))
        .collect()
}

/// Fewer sites is better.
fn score(figure: &str) -> f32 {
    -crate::hig_ratchet_tests::first_number(figure)
}

#[test]
fn text_is_not_dimmed_where_it_is_drawn() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "O1 text dimming",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Score(score),
    }
    .assert(&crate::hig_ratchet_tests::scored(violations()), "");
}

/// The instances the scan landed on, as they were: `focus.rs`'s muted hint
/// at 80% and a disabled row dimmed after its colour (`upkeep/mod.rs`).
#[test]
fn the_scan_catches_both_shapes() {
    let focus = "            .text_color(p.muted.opacity(0.8))";
    assert_eq!(dimmed(focus), ["p.muted.opacity(0.8)"]);
    let upkeep = ".when(!enabled, |d| d.text_color(p.muted).opacity(0.6))";
    assert_eq!(dimmed(upkeep), ["p.muted then .opacity(..)"]);
    assert!(dimmed(".text_color(p.muted).child(x)").is_empty());
}

/// A test module in its own file (`#[cfg(test)] mod tests;`, as
/// `about/mod.rs` declares above its code) is no cut: cutting at any
/// `mod tests` hid seven files from the scan.
#[test]
fn a_test_module_in_its_own_file_hides_nothing() {
    let about = "#[cfg(test)]\nmod tests;\n\nfn f() { div().text_color(p.muted.opacity(0.8)) }\n";
    assert_eq!(dimmed(product(about)), ["p.muted.opacity(0.8)"]);
    let inline = "fn f() {}\n#[cfg(test)]\nmod tests {\n    x.text_color(p.ink.opacity(0.5))\n}\n";
    assert!(dimmed(product(inline)).is_empty());
}
