//! A `next(self) -> Option<Self>` chain walks every variant of its enum
//! exactly once: one head, one tail, no variant visited twice and none
//! left unreachable.
//!
//! The chain is the mechanism behind two ratchets in blyg-ivm's oracle
//! (`crates/blyg-ivm/src/tests/oracle/bent.rs`'s `FAULTS`, and `HOMES` in
//! `crates/blyg-ivm/src/tests/oracle/fault_tests.rs`): a variant added to
//! the enum must be given an arm, because the match is exhaustive, and the
//! count the ratchet holds is what catches an arm that doesn't splice the
//! variant into the walk.
//!
//! **What the counts cannot catch is a merge that moves them and the chain
//! together.** Two agent waves each added five faults to `Fault` and each
//! raised `FAULTS` 13 → 18. Git merged the two identical constants to 18
//! with no conflict at all; the variant list and the chain *did* conflict
//! and were resolved as a union, so the merged enum had 23 variants, two
//! arms returned `None`, and `Fault::all()` walked the first wave's tail,
//! stopped there, counted 18 and agreed with the constant. Five faults
//! went uncontrolled with 153 tests passing. Only clippy noticed, by the
//! luck of both waves having spliced at the same variant and so left a
//! duplicate match arm — a splice one variant apart would have passed
//! everything.
//!
//! So this scan reads the chain's shape rather than its length, which is
//! not a quantity a merge can satisfy by agreeing with itself. It reads
//! every Rust file of the workspace's crates, and for each
//! `fn next(self) -> Option<Self>` whose body is a `match self`, requires:
//!
//! - every arm reads `Self::A => Some(Self::B)` or `Self::A => None`;
//! - no variant has two arms, and no two arms point at one variant;
//! - exactly one arm returns `None` (the tail), and exactly one variant is
//!   nobody's successor (the head);
//! - walking from the head reaches every variant the match names.
//!
//! The last is what rules out a chain that is well-formed in pieces: a
//! ring off to one side satisfies every count there is and is never
//! walked.
//!
//! A `next` built from an array rather than a match (`FlatStep::next` in
//! `crates/blyg-app/src/onboarding/mod.rs`) is not a chain and is not read
//! here: its list can disagree with its enum, which is what a count — the
//! `HOMES` ratchet's other half — is for.

use std::collections::{BTreeMap, BTreeSet};

use crate::timing_scan::{code_only, crates_dir, is_ident, workspace_files};

/// The signature a chain is recognised by.
const SIGNATURE: &str = "fn next(self) -> Option<Self>";

/// One arm: the variant it matches, and the variant it points at (`None`
/// at the tail).
type Arm = (String, Option<String>);

/// One `next` chain found in a file.
#[derive(Debug, PartialEq)]
struct Chain {
    /// 1-based, so a report can be opened.
    line: usize,
    arms: Vec<Arm>,
    /// Arms this scan could not read, verbatim.
    unreadable: Vec<String>,
}

/// The `{…}` block that starts at or after `at`, as a byte range of its
/// contents.
fn block_after(code: &str, at: usize) -> Option<std::ops::Range<usize>> {
    let open = at + code[at..].find('{')?;
    let mut depth = 0usize;
    for (i, c) in code[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + 1..open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `Self::A => Some(Self::B)` or `Self::A => None`, whitespace already
/// collapsed. `None` when it is neither.
fn read_arm(piece: &str) -> Option<Arm> {
    let variant =
        |name: &str| (!name.is_empty() && name.bytes().all(is_ident)).then(|| name.to_string());
    let (left, right) = piece.split_once("=>")?;
    let from = variant(left.trim().strip_prefix("Self::")?)?;
    let right = right.trim();
    if right == "None" {
        return Some((from, None));
    }
    let to = variant(right.strip_prefix("Some(Self::")?.strip_suffix(')')?)?;
    Some((from, Some(to)))
}

/// Every chain in `text`.
fn chains(text: &str) -> Vec<Chain> {
    // Comments and string literals blanked, offsets kept, so a trailing
    // comment on an arm is gone and a brace in a literal can't mislead.
    let code = code_only(text);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = code[from..].find(SIGNATURE) {
        let at = from + found;
        from = at + SIGNATURE.len();
        let Some(body) = block_after(&code, at) else {
            continue;
        };
        from = body.end;
        let Some(matched) = code[body.clone()].find("match self") else {
            continue;
        };
        let Some(arms) = block_after(&code, body.start + matched) else {
            continue;
        };
        // Split on `,`: no arm of either shape holds one, so a piece is
        // an arm or something this scan must say it cannot read.
        let flat = code[arms].split_whitespace().collect::<Vec<_>>().join(" ");
        let mut chain = Chain {
            line: code[..at].matches('\n').count() + 1,
            arms: Vec::new(),
            unreadable: Vec::new(),
        };
        for piece in flat.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            match read_arm(piece) {
                Some(arm) => chain.arms.push(arm),
                None => chain.unreadable.push(piece.to_string()),
            }
        }
        out.push(chain);
    }
    out
}

/// What is wrong with one chain, as lines a report can print.
fn complaints(file: &str, chain: &Chain) -> Vec<String> {
    let at = format!("{file}:{}", chain.line);
    let mut bad: Vec<String> = chain
        .unreadable
        .iter()
        .map(|piece| {
            format!(
                "{at}: this scan can't read the arm `{piece}`. Every arm of a \
                 chain reads `Self::A => Some(Self::B)` or `Self::A => None`, \
                 one per variant, so that the walk is readable without running it"
            )
        })
        .collect();

    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (from, _) in &chain.arms {
        *seen.entry(from.as_str()).or_default() += 1;
    }
    for (variant, count) in seen.iter().filter(|(_, c)| **c > 1) {
        bad.push(format!(
            "{at}: `{variant}` has {count} arms. Two waves splicing their own \
             tail onto one variant is how a merge orphans the variants after it"
        ));
    }

    let mut pointed: BTreeMap<&str, usize> = BTreeMap::new();
    let mut tails = Vec::new();
    for (from, to) in &chain.arms {
        match to {
            Some(to) => *pointed.entry(to.as_str()).or_default() += 1,
            None => tails.push(from.as_str()),
        }
    }
    for (variant, count) in pointed.iter().filter(|(_, c)| **c > 1) {
        bad.push(format!(
            "{at}: {count} arms point at `{variant}`, so the walk forks and \
             the variants down the other branch are never reached"
        ));
    }
    if tails.len() != 1 {
        bad.push(format!(
            "{at}: the chain ends {} times ({}). It must end once: every arm \
             but the last names its successor, so a second `None` cuts the \
             walk short of the variants after it",
            tails.len(),
            if tails.is_empty() {
                "never".to_string()
            } else {
                tails.join(", ")
            }
        ));
    }

    let named: BTreeSet<&str> = seen.keys().copied().collect();
    for to in pointed.keys().filter(|to| !named.contains(*to)) {
        bad.push(format!(
            "{at}: the chain points at `{to}`, which has no arm"
        ));
    }
    let heads: Vec<&str> = named
        .iter()
        .copied()
        .filter(|v| !pointed.contains_key(v))
        .collect();
    if heads.len() != 1 {
        bad.push(format!(
            "{at}: {} variants are nobody's successor ({}). Exactly one is the \
             head; another is a variant the walk never reaches",
            heads.len(),
            if heads.is_empty() {
                "none".to_string()
            } else {
                heads.join(", ")
            }
        ));
    }

    // Only worth walking once the shape above holds; otherwise the
    // complaints already name the reason.
    if bad.is_empty() {
        let next: BTreeMap<&str, Option<&str>> = chain
            .arms
            .iter()
            .map(|(from, to)| (from.as_str(), to.as_deref()))
            .collect();
        let mut walked = BTreeSet::new();
        let mut here = Some(heads[0]);
        while let Some(variant) = here {
            if !walked.insert(variant) {
                break;
            }
            here = next.get(variant).copied().flatten();
        }
        let missed: Vec<&str> = named.difference(&walked).copied().collect();
        if !missed.is_empty() {
            bad.push(format!(
                "{at}: the walk from `{}` never reaches {}. A chain in two \
                 pieces satisfies every count there is",
                heads[0],
                missed.join(", ")
            ));
        }
    }
    bad
}

#[test]
fn every_next_chain_walks_every_variant_once() {
    let root = crates_dir();
    let mut bad = Vec::new();
    let mut found = 0;
    for file in workspace_files(root) {
        let text = std::fs::read_to_string(root.join(&file)).unwrap();
        if !text.contains(SIGNATURE) {
            continue;
        }
        for chain in chains(&text) {
            found += 1;
            bad.extend(complaints(&file, &chain));
        }
    }
    assert!(
        found > 0,
        "no `{SIGNATURE}` chain was found at all — the scan has stopped \
         reading the thing it is for"
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The real instance: `Fault::next` as the union of the two waves that
/// merged on 2026-11-29, verbatim from `git merge-file` on the two sides
/// (`f140838`, `9b5ef80`) over their base (`2430419`).
const MERGED_WAVES: &str = r#"
    fn next(self) -> Option<Self> {
        match self {
            Self::None => Some(Self::DropOutput),
            Self::DropOutput => Some(Self::ShiftValue),
            Self::ShiftValue => Some(Self::NoOpUpdates),
            Self::NoOpUpdates => Some(Self::DuplicateKeys),
            Self::DuplicateKeys => Some(Self::LeakState),
            Self::LeakState => Some(Self::ReversedOrder),
            Self::ReversedOrder => Some(Self::StaleHeldValue),
            Self::StaleHeldValue => Some(Self::BoundedBuffer),
            Self::BoundedBuffer => Some(Self::RetractByKeyIgnoringValue),
            Self::RetractByKeyIgnoringValue => Some(Self::RecomputeSortKeyAtRemoval),
            Self::RecomputeSortKeyAtRemoval => Some(Self::DirtyTooNarrow),
            Self::DirtyTooNarrow => Some(Self::CountSignum),
            Self::CountSignum => Some(Self::JoinMissesOneSide),
            Self::JoinMissesOneSide => Some(Self::JoinForgetsRetraction),
            Self::JoinForgetsRetraction => Some(Self::ArgMaxOnlyWhenWinnerChanges),
            Self::ArgMaxOnlyWhenWinnerChanges => Some(Self::UnionCollidesKeys),
            Self::UnionCollidesKeys => Some(Self::ReparamEmitsState),
            Self::ReparamEmitsState => None,
            Self::CountSignum => Some(Self::KeepResorts),
            // The history operators' faults; the bent operators carrying
            // them are in `history_bent`.
            Self::KeepResorts => Some(Self::KeepNewAtBottom),
            Self::KeepNewAtBottom => Some(Self::KeepDropsDuplicate),
            Self::KeepDropsDuplicate => Some(Self::KeepLeaksRows),
            Self::KeepLeaksRows => Some(Self::PaceDoesNotSink),
            Self::PaceDoesNotSink => None,
        }
    }
"#;

#[test]
fn the_merge_that_spliced_two_tails_is_caught() {
    let found = chains(MERGED_WAVES);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].unreadable, Vec::<String>::new());
    assert_eq!(
        found[0].arms.len(),
        24,
        "23 variants, and `CountSignum` twice"
    );
    let bad = complaints("bent.rs", &found[0]);
    assert!(
        bad.iter().any(|b| b.contains("`CountSignum` has 2 arms")),
        "{bad:#?}"
    );
    assert!(
        bad.iter()
            .any(|b| b.contains("ends 2 times (ReparamEmitsState, PaceDoesNotSink)")),
        "{bad:#?}"
    );
}

#[test]
fn a_chain_that_walks_every_variant_passes() {
    let text = r#"
impl Step {
    /// The step after this one.
    fn next(self) -> Option<Self> {
        match self {
            Self::One => Some(Self::Two), // a comment, and a `=> None` in it
            Self::Two => Some(Self::Three),
            Self::Three => None,
        }
    }
}
"#;
    let found = chains(text);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].arms.len(), 3);
    assert_eq!(complaints("x.rs", &found[0]), Vec::<String>::new());
}

#[test]
fn a_chain_in_two_pieces_is_caught_though_every_count_holds() {
    // One head, one tail, no duplicate arm, nothing pointed at twice —
    // and `Four` and `Five` are a ring the walk never enters.
    let text = r#"
    fn next(self) -> Option<Self> {
        match self {
            Self::One => Some(Self::Two),
            Self::Two => None,
            Self::Four => Some(Self::Five),
            Self::Five => Some(Self::Four),
        }
    }
"#;
    let found = chains(text);
    let bad = complaints("x.rs", &found[0]);
    assert!(
        bad.iter()
            .any(|b| b.contains("never reaches Five, Four") || b.contains("never reaches Four")),
        "{bad:#?}"
    );
}

#[test]
fn an_arm_the_scan_cannot_read_is_reported() {
    let text = r#"
    fn next(self) -> Option<Self> {
        match self {
            Self::One => Some(Self::Two),
            other => other.lookup(),
        }
    }
"#;
    let found = chains(text);
    assert_eq!(found[0].arms.len(), 1, "{found:#?}");
    let bad = complaints("x.rs", &found[0]);
    assert!(
        bad.iter().any(|b| b.contains("can't read the arm")),
        "{bad:#?}"
    );
}

#[test]
fn a_next_built_from_an_array_is_not_a_chain() {
    let text = r#"
    fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }
"#;
    assert_eq!(chains(text), Vec::<Chain>::new());
}
