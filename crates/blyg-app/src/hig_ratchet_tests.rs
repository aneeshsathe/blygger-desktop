//! The one ratchet every HIG oracle (`hig_*_tests`, `a11y_names_tests`,
//! `reduce_motion_tests`, `type_scale_tests`) holds its reviewed baseline
//! with.
//!
//! An oracle is a law and the list of places today's code breaks it. Each
//! landed red: with its baseline emptied it fails and names the real
//! violations, which were then written into the baseline so CI stays green
//! while the oracle is real. The baseline only shrinks. A line is a
//! violation the HIG plan is to fix, never an exception: a deliberate
//! exception belongs in the oracle's own reviewed list, with its reason.
//!
//! A baseline line is `<key> | <figure>`, or `<key>` alone for an oracle
//! whose findings carry no figure ([`Measure::Listed`]); `#` starts a
//! comment line. The oracle's [`Measure`] compares a figure with its line:
//!
//! - a finding the baseline doesn't list is **new**, and fails;
//! - a figure **worse** than its line fails, and no baseline edit lets it
//!   through (fix the code; a line is never lowered);
//! - a **better** (or reworded) figure fails until its line is updated;
//! - a line no longer found is **stale**, and fails until it is deleted.
//!
//! Findings are a multiset: a key found twice is counted, never collapsed.
//! A counting oracle ([`Measure::Count`]) has that count as its figure,
//! higher being worse; to any other, a key found twice is itself a
//! failure. A line listed twice, or one that doesn't parse, fails with its
//! line number. On any failure the message ends with the whole current
//! list, ready to paste into the baseline after review.

use std::collections::BTreeMap;

/// How an oracle's figures compare.
#[derive(Clone, Copy)]
pub(crate) enum Measure {
    /// No figure: the line is the key, and the key is found once.
    Listed,
    /// The figure is how many times the key was found; more is worse.
    Count,
    /// The figure is the oracle's text, read by the function into a score,
    /// higher being better.
    Score(fn(&str) -> f32),
}

/// One violation an oracle found: the baseline key, and its figure (empty
/// for [`Measure::Listed`] and [`Measure::Count`], which count findings).
/// `note` says where and what, for the failure message; it isn't compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub key: String,
    pub figure: String,
    pub note: String,
}

impl Finding {
    /// A finding with no figure (for `Listed` and `Count`).
    pub(crate) fn key(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            figure: String::new(),
            note: String::new(),
        }
    }

    /// A finding measured at `figure` (for `Score`).
    pub(crate) fn scored(key: impl Into<String>, figure: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            figure: figure.into(),
            note: String::new(),
        }
    }

    pub(crate) fn noted(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

/// Findings with no figure, one per key given (for `Listed` and `Count`).
pub(crate) fn keys(found: impl IntoIterator<Item = String>) -> Vec<Finding> {
    found.into_iter().map(Finding::key).collect()
}

/// Findings from `key → figure` (for `Score`).
pub(crate) fn scored(found: BTreeMap<String, String>) -> Vec<Finding> {
    found
        .into_iter()
        .map(|(k, v)| Finding::scored(k, v))
        .collect()
}

/// An oracle's reviewed baseline.
pub(crate) struct Baseline<'a> {
    /// The oracle, for the message.
    pub oracle: &'a str,
    /// The baseline file, from the repo root, for the message.
    pub path: &'a str,
    /// The baseline file's text.
    pub text: &'a str,
    pub measure: Measure,
}

/// A parsed line: its figure and its line number, from 1.
struct Line {
    figure: String,
    at: usize,
}

impl Baseline<'_> {
    fn parse(&self) -> Result<BTreeMap<String, Line>, Vec<String>> {
        let mut out: BTreeMap<String, Line> = BTreeMap::new();
        let mut errors = Vec::new();
        for (n, l) in self.text.lines().enumerate() {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let at = n + 1;
            let (key, figure) = match self.measure {
                Measure::Listed => (l, ""),
                Measure::Count | Measure::Score(_) => match l.rsplit_once(" | ") {
                    Some((k, v)) => (k.trim(), v.trim()),
                    None => {
                        errors.push(format!(
                            "{}:{at}: want `<key> | <figure>`, got `{l}`",
                            self.path
                        ));
                        continue;
                    }
                },
            };
            if let Measure::Count = self.measure
                && !figure.parse::<usize>().is_ok_and(|c| c > 0)
            {
                errors.push(format!(
                    "{}:{at}: the count `{figure}` is not a number above 0",
                    self.path
                ));
                continue;
            }
            if let Some(first) = out.get(key) {
                errors.push(format!(
                    "{}:{at}: `{key}` is listed twice (first at line {})",
                    self.path, first.at
                ));
                continue;
            }
            out.insert(
                key.to_string(),
                Line {
                    figure: figure.to_string(),
                    at,
                },
            );
        }
        if errors.is_empty() {
            Ok(out)
        } else {
            Err(errors)
        }
    }

    /// The findings grouped by key, each key's figure as its line would
    /// read: the count for `Count`. Keys found twice by a `Listed` or
    /// `Score` oracle come back in the second list.
    fn current(&self, found: &[Finding]) -> (BTreeMap<String, String>, Vec<String>) {
        let mut by_key: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
        for f in found {
            by_key.entry(&f.key).or_default().push(f);
        }
        let mut now = BTreeMap::new();
        let mut twice = Vec::new();
        for (key, fs) in by_key {
            let figure = match self.measure {
                Measure::Count => fs.len().to_string(),
                Measure::Listed | Measure::Score(_) => {
                    if fs.len() > 1 {
                        twice.push(format!(
                            "found twice: {key} ({} times: {}): an oracle's findings each have their own key",
                            fs.len(),
                            fs.iter()
                                .map(|f| show(key, &f.figure))
                                .collect::<Vec<_>>()
                                .join("; ")
                        ));
                    }
                    fs[0].figure.clone()
                }
            };
            now.insert(key.to_string(), figure);
        }
        (now, twice)
    }

    /// Is `figure` worse than the line's `was`?
    fn worse(&self, figure: &str, was: &str) -> bool {
        match self.measure {
            Measure::Listed => false,
            Measure::Count => count(figure) > count(was),
            Measure::Score(score) => score(figure) < score(was),
        }
    }

    /// What's wrong between `found` and the baseline, or `None` when they
    /// agree. The message ends with the whole current list.
    pub(crate) fn check(&self, found: &[Finding]) -> Option<String> {
        let (now, mut problems) = self.current(found);
        let notes = |key: &str| -> String {
            found
                .iter()
                .filter(|f| f.key == key && !f.note.is_empty())
                .map(|f| format!("\n      {}", f.note))
                .collect()
        };
        match self.parse() {
            Err(errors) => problems.extend(errors),
            Ok(listed) => {
                for (key, figure) in &now {
                    match listed.get(key) {
                        None => problems.push(format!(
                            "new: {}{}",
                            show(key, figure),
                            notes(key)
                        )),
                        Some(was) if self.worse(figure, &was.figure) => problems.push(format!(
                            "worse: {} (line {}: {}): fix the code; a baseline line is never lowered{}",
                            show(key, figure),
                            was.at,
                            was.figure,
                            notes(key)
                        )),
                        Some(was) if *figure != was.figure => problems.push(format!(
                            "better: {} (line {}: {}): update the line",
                            show(key, figure),
                            was.at,
                            was.figure
                        )),
                        Some(_) => {}
                    }
                }
                for (key, was) in &listed {
                    if !now.contains_key(key) {
                        problems.push(format!(
                            "stale: {} (line {}): passes now, delete the line",
                            show(key, &was.figure),
                            was.at
                        ));
                    }
                }
            }
        }
        if problems.is_empty() {
            return None;
        }
        Some(format!(
            "{}: the violations differ from {} (it only shrinks).\n{}\n\n\
             Today's violations, for review (paste-ready):\n{}",
            self.oracle,
            self.path,
            problems
                .iter()
                .map(|p| format!("  {p}"))
                .collect::<Vec<_>>()
                .join("\n"),
            current_lines(&now)
        ))
    }

    /// Fail with [`Baseline::check`]'s message and `advice`, if they
    /// disagree.
    #[track_caller]
    pub(crate) fn assert(&self, found: &[Finding], advice: &str) {
        if let Some(msg) = self.check(found) {
            if advice.is_empty() {
                panic!("{msg}");
            }
            panic!("{msg}\n\n{advice}");
        }
    }
}

/// A key and figure as a baseline line spells them.
fn show(key: &str, figure: &str) -> String {
    if figure.is_empty() {
        key.to_string()
    } else {
        format!("{key} | {figure}")
    }
}

fn current_lines(now: &BTreeMap<String, String>) -> String {
    now.iter()
        .map(|(k, v)| show(k, v))
        .collect::<Vec<_>>()
        .join("\n")
}

fn count(figure: &str) -> usize {
    figure.parse().unwrap_or(0)
}

/// The first number in a figure (`3.61 < 4.5` → 3.61), for a `Score`.
pub(crate) fn first_number(figure: &str) -> f32 {
    figure
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|w| w.parse().ok())
        .unwrap_or_else(|| panic!("no number in {figure:?}"))
}

fn base(text: &str, measure: Measure) -> Baseline<'_> {
    Baseline {
        oracle: "self-test",
        path: "b.txt",
        text,
        measure,
    }
}

fn found(ks: &[&str]) -> Vec<Finding> {
    keys(ks.iter().map(|k| k.to_string()))
}

fn fails(b: &Baseline, found: &[Finding], want: &[&str]) {
    let e = b
        .check(found)
        .unwrap_or_else(|| panic!("passed with {:?}", b.text));
    for w in want {
        assert!(e.contains(w), "wanted {w:?} in:\n{e}");
    }
}

#[test]
fn a_score_fails_on_new_worse_better_and_stale_lines() {
    let m = Measure::Score(first_number);
    let found = [Finding::scored("t | a", "3 < 4.5")];
    assert_eq!(base("# c\n\nt | a | 3 < 4.5\n", m).check(&found), None);
    fails(&base("", m), &found, &["new: t | a | 3 < 4.5"]);
    fails(
        &base("t | a | 4 < 4.5\n", m),
        &found,
        &["worse: t | a | 3 < 4.5 (line 1: 4 < 4.5)", "never lowered"],
    );
    fails(
        &base("t | a | 2 < 4.5\n", m),
        &found,
        &["better: t | a | 3 < 4.5 (line 1: 2 < 4.5): update the line"],
    );
    fails(
        &base("t | a | 3 < 4.5\nt | b | 1 < 4.5\n", m),
        &found,
        &["stale: t | b | 1 < 4.5 (line 2)"],
    );
    // Every failure ends with the current list, paste-ready.
    fails(&base("", m), &found, &["(paste-ready):\nt | a | 3 < 4.5"]);
}

#[test]
fn a_count_is_a_figure_where_more_is_worse() {
    let found = found(&["a.rs f", "a.rs f", "a.rs g"]);
    let m = Measure::Count;
    assert_eq!(base("a.rs f | 2\na.rs g | 1\n", m).check(&found), None);
    fails(
        &base("a.rs f | 1\na.rs g | 1\n", m),
        &found,
        &["worse: a.rs f | 2 (line 1: 1)"],
    );
    fails(&base("a.rs f | 2\n", m), &found, &["new: a.rs g | 1"]);
    fails(
        &base("a.rs f | 3\na.rs g | 1\na.rs h | 1\n", m),
        &found,
        &[
            "better: a.rs f | 2 (line 1: 3): update the line",
            "stale: a.rs h | 1 (line 3)",
            "(paste-ready):\na.rs f | 2\na.rs g | 1",
        ],
    );
}

/// A fix in one function and a new violation of another kind there
/// don't pass as a swap, since the kind is part of the key.
#[test]
fn a_keyed_count_refuses_a_fix_swapped_for_a_new_violation() {
    let m = Measure::Count;
    fails(
        &base("a.rs f 8.5 | 1\n", m),
        &found(&["a.rs f 9"]),
        &["new: a.rs f 9 | 1", "stale: a.rs f 8.5 | 1"],
    );
    assert_eq!(
        base("a.rs f 8.5 | 1\n", m).check(&found(&["a.rs f 8.5"])),
        None
    );
}

#[test]
fn a_listed_baseline_is_keys_alone() {
    let m = Measure::Listed;
    let found = found(&["mac: no Window menu", "mac: no Format menu"]);
    assert_eq!(
        base("# c\nmac: no Window menu\nmac: no Format menu\n", m).check(&found),
        None
    );
    fails(
        &base("mac: no Window menu\n", m),
        &found,
        &["new: mac: no Format menu"],
    );
    fails(
        &base(
            "mac: no Window menu\nmac: no Format menu\nmac: no File menu\n",
            m,
        ),
        &found,
        &["stale: mac: no File menu (line 3)"],
    );
}

/// Findings are a multiset: a duplicate is counted, never collapsed.
#[test]
fn a_finding_twice_is_counted() {
    // A counting oracle: two is worse than the line's one.
    fails(
        &base("k | 1\n", Measure::Count),
        &found(&["k", "k"]),
        &["worse: k | 2"],
    );
    // Any other: the second is a failure of its own.
    fails(
        &base("k\n", Measure::Listed),
        &found(&["k", "k"]),
        &["found twice: k (2 times"],
    );
    fails(
        &base("k | 3\n", Measure::Score(first_number)),
        &[Finding::scored("k", "3"), Finding::scored("k", "5")],
        &["found twice: k (2 times: k | 3; k | 5)"],
    );
}

#[test]
fn a_line_listed_twice_fails_with_its_line_number() {
    fails(
        &base("a\n\na\n", Measure::Listed),
        &found(&["a"]),
        &["b.txt:3: `a` is listed twice (first at line 1)"],
    );
    fails(
        &base("a | 1\na | 2\n", Measure::Count),
        &found(&["a"]),
        &["b.txt:2: `a` is listed twice"],
    );
}

#[test]
fn a_line_that_doesnt_parse_fails_with_its_line_number() {
    for (text, measure, want) in [
        (
            "# c\na.rs f 2\n",
            Measure::Count,
            "b.txt:2: want `<key> | <figure>`, got `a.rs f 2`",
        ),
        (
            "a.rs f | 0\n",
            Measure::Count,
            "b.txt:1: the count `0` is not a number above 0",
        ),
        (
            "a.rs f | x\n",
            Measure::Count,
            "b.txt:1: the count `x` is not a number above 0",
        ),
        (
            "\nt a 3\n",
            Measure::Score(first_number),
            "b.txt:2: want `<key> | <figure>`",
        ),
    ] {
        fails(&base(text, measure), &[], &[want]);
    }
}

#[test]
fn a_note_says_where_a_new_or_worse_finding_is() {
    let found = [Finding::key("a.rs f").noted("a.rs:12: a bare ×")];
    fails(
        &base("", Measure::Count),
        &found,
        &["new: a.rs f | 1\n      a.rs:12: a bare ×"],
    );
}

#[test]
fn advice_follows_the_message() {
    let r = std::panic::catch_unwind(|| {
        base("", Measure::Listed).assert(&found(&["k"]), "Fix it.");
    });
    let e = r.expect_err("a new finding fails");
    let msg = e.downcast_ref::<String>().expect("a message");
    assert!(msg.contains("new: k") && msg.ends_with("Fix it."), "{msg}");
}
