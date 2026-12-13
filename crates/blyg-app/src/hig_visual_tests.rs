//! HIG visual-design oracles (`docs/hig-plan/03-visual-layout.md` §4): laws
//! about what Burrow draws, each checked against every built-in theme or a
//! list of scenes.
//!
//! - `contrast_tests`: the listed text/ground pairs read, and text isn't dimmed
//!   at the call site (O1).
//! - `hit_targets_tests`: every measured click target is at least 20×20 pt (O3).
//! - `concentric_tests`: a listed nested corner is no rounder than its parent
//!   allows (O4).
//!
//! Each oracle landed while the app still broke its law, so each compares
//! what it finds with a reviewed baseline in `crates/blyg-app/fixtures/`
//! ([`ratchet`]). The baseline only shrinks: a violation not on it fails;
//! a figure worse than its line fails, with no way out but fixing the code;
//! a better figure, or a line that now passes, fails until the line is
//! updated or deleted. Each oracle also has a self-test that holds a real
//! instance it caught.

mod concentric_tests;
mod contrast_tests;
mod hit_targets_tests;
mod text_dimming_tests;

use std::collections::BTreeMap;

/// Compare `found` (a violation's key → the figure it was measured at)
/// with the baseline `text` (lines `<key> | <figure>`, `#` comments).
/// `score` reads a figure, higher being better. Fails on a violation the
/// baseline doesn't list, on a figure worse than its line (the line is
/// never lowered to match: fix the code), on a better or reworded figure
/// (update the line), and on a line no longer found (delete it). The
/// message holds the whole current list.
pub(crate) fn ratchet(
    oracle: &str,
    path: &str,
    text: &str,
    found: &BTreeMap<String, String>,
    score: fn(&str) -> f32,
) {
    let baseline = parse(path, text);
    let mut problems = Vec::new();
    for (key, figure) in found {
        match baseline.get(key) {
            None => problems.push(format!("new: {key} | {figure}")),
            Some(was) if score(figure) < score(was) => problems.push(format!(
                "worse: {key} | {figure} (baseline {was}): fix the code; a baseline line is never lowered"
            )),
            Some(was) if figure != was => problems.push(format!(
                "better: {key} | {figure} (baseline {was}): update the line"
            )),
            Some(_) => {}
        }
    }
    for (key, was) in &baseline {
        if !found.contains_key(key) {
            problems.push(format!(
                "stale: {key} | {was} (passes now: delete the line)"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "{oracle}: the violations differ from {path}.\n{}\n\nToday's violations, for review:\n{}",
        problems.join("\n"),
        lines(found)
    );
}

/// `found` as baseline lines.
pub(crate) fn lines(found: &BTreeMap<String, String>) -> String {
    found
        .iter()
        .map(|(k, v)| format!("{k} | {v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The first number in a figure (`3.61 < 4.5` → 3.61).
pub(crate) fn first_number(figure: &str) -> f32 {
    figure
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|w| w.parse().ok())
        .unwrap_or_else(|| panic!("no number in {figure:?}"))
}

fn parse(path: &str, text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for l in text.lines().map(str::trim) {
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let (k, v) = l
            .rsplit_once(" | ")
            .unwrap_or_else(|| panic!("{path}: a line without ` | <figure>`: {l}"));
        let dup = out.insert(k.trim().to_string(), v.trim().to_string());
        assert!(dup.is_none(), "{path}: {} is listed twice", k.trim());
    }
    out
}

#[test]
fn the_ratchet_fails_on_new_worse_better_stale_and_duplicate_lines() {
    let found: BTreeMap<String, String> = [("a".to_string(), "3 < 4.5".to_string())].into();
    ratchet(
        "self-test",
        "-",
        "# comment\na | 3 < 4.5\n",
        &found,
        first_number,
    );
    for baseline in [
        "",
        "a | 4 < 4.5\n",
        "a | 2 < 4.5\n",
        "a | 3 < 4.5\nb | 1 < 4.5\n",
        "a | 3 < 4.5\na | 3 < 4.5\n",
    ] {
        let r =
            std::panic::catch_unwind(|| ratchet("self-test", "-", baseline, &found, first_number));
        assert!(r.is_err(), "passed with baseline {baseline:?}");
    }
}
