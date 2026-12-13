//! The reviewed baselines the HIG oracles (`hig_*_tests.rs`) land with.
//!
//! An oracle is a law and the list of places today's code breaks it. Each
//! one lands red: run with its baseline file emptied, it fails and names
//! the real violations. Those violations are then written into the
//! baseline, one per line, so CI stays green while the oracle is real:
//!
//! - a violation that isn't in the baseline fails the test (a new one, or
//!   an old one written differently);
//! - a baseline line that no longer violates fails it too (stale), so the
//!   change that fixes a violation also deletes its line.
//!
//! The baseline only shrinks. A line is a violation the work in the HIG
//! plan is to fix, never an exception: a deliberate exception belongs in
//! the oracle's own reviewed list, with its reason.

/// The lines of a baseline file: trimmed, without blanks and `#` comments.
pub(crate) fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// What's wrong between the violations `found` and the baseline's `text`,
/// or `None` when they agree. `path` names the baseline for the message.
pub(crate) fn disagreement(
    oracle: &str,
    path: &str,
    text: &str,
    found: &[String],
) -> Option<String> {
    let listed = lines(text);
    let mut out = String::new();
    let mut seen = std::collections::BTreeSet::new();
    let dupes: Vec<&String> = listed.iter().filter(|l| !seen.insert(*l)).collect();
    if !dupes.is_empty() {
        out.push_str(&format!("{path} lists a line twice:\n"));
        for d in dupes {
            out.push_str(&format!("  {d}\n"));
        }
    }
    let new: Vec<&String> = found.iter().filter(|f| !listed.contains(f)).collect();
    if !new.is_empty() {
        out.push_str(&format!(
            "{oracle}: {} violation(s) the baseline doesn't list. Fix them; the \
             baseline ({path}) only shrinks:\n",
            new.len()
        ));
        for n in new {
            out.push_str(&format!("  {n}\n"));
        }
    }
    let stale: Vec<&String> = listed.iter().filter(|l| !found.contains(l)).collect();
    if !stale.is_empty() {
        out.push_str(&format!(
            "{oracle}: {} baseline line(s) no longer violate. Delete them from {path}:\n",
            stale.len()
        ));
        for s in stale {
            out.push_str(&format!("  {s}\n"));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Fail with the disagreement, if there is one.
#[track_caller]
pub(crate) fn assert_matches(oracle: &str, path: &str, text: &str, found: &[String]) {
    if let Some(msg) = disagreement(oracle, path, text, found) {
        panic!("{msg}");
    }
}

#[test]
fn new_and_stale_lines_both_fail() {
    let found = vec!["a".to_string(), "b".to_string()];
    assert_eq!(disagreement("o", "p", "# c\n\na\nb\n", &found), None);
    let new = disagreement("o", "p", "a\n", &found).expect("b is new");
    assert!(
        new.contains("doesn't list") && new.contains("  b\n"),
        "{new}"
    );
    let stale = disagreement("o", "p", "a\nb\nc\n", &found).expect("c is stale");
    assert!(
        stale.contains("no longer violate") && stale.contains("  c\n"),
        "{stale}"
    );
    let twice = disagreement("o", "p", "a\na\nb\n", &found).expect("a is twice");
    assert!(twice.contains("twice"), "{twice}");
}
